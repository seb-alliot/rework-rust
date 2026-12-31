//! Every two minutes: who answered is told that a meeting starts, then that it is over, half
//! an hour later (`staffLeadershipService.ts`, `processMeetingNotifications`).
use runique::{chrono::TimeDelta, prelude::*, sea_orm::Condition};

use base_database::db::now;
use discord_shared::{checks::failures::Failed, server::servers::is_still_served};
use entities_team::{
    staff_meeting::{self as meeting, Column, MeetingStatus},
    staff_meeting_presence as presence,
};
use guild_core::{language, staff_rows::staff_by_id};
use member_notifications::{
    kinds::{Kind, MEETING_ENDED, MEETING_STARTED, Severity},
    sending::{Notice, Ways, send_to_each},
};

/// How long after its start a meeting is said to be over.
const LASTS: TimeDelta = TimeDelta::minutes(30);
const TWO_MINUTES: TimeDelta = TimeDelta::minutes(2);
/// A meeting moved since it was told of is told of again.
const TOLD_FOR: TimeDelta = TimeDelta::minutes(5);

#[derive(Clone, Copy)]
enum Moment {
    Start,
    End,
}

pub async fn send_due(engine: &AEngine) -> Result<(), Failed> {
    let db = &engine.db;
    let now = now();
    let starts = (now - TimeDelta::minutes(1), now + TWO_MINUTES);
    let ends = (now - LASTS - TWO_MINUTES, now - LASTS + TWO_MINUTES);
    for (moment, (from, to)) in [(Moment::Start, starts), (Moment::End, ends)] {
        let due = search!(meeting::Entity =>
            Status eq MeetingStatus::Scheduled, ScheduledAt range (from, to))
        .all(db)
        .await?;
        for held in &due {
            if let Err(error) = remind(db, held, moment, now).await {
                tracing::error!(%error, meeting_id = held.id, "réunion non rappelée");
            }
        }
    }
    Ok(())
}

async fn remind(
    db: &ADb,
    held: &meeting::Model,
    moment: Moment,
    now: NaiveDateTime,
) -> Result<(), DbErr> {
    if !is_still_served(&held.guild_id).await || !is_mine_to_tell(db, held, moment, now).await? {
        return Ok(());
    }
    let answers = search!(presence::Entity => MeetingId eq held.id.as_str())
        .all(db)
        .await?;
    let lines = answers.iter().map(|answer| answer.staff_user_id.as_str());
    let staff = staff_by_id(db, lines).await?;

    let (kind, name): (&'static Kind, _) = match moment {
        Moment::Start => (&MEETING_STARTED, "started"),
        Moment::End => (&MEETING_ENDED, "ended"),
    };
    let lang = language::spoken_on(db, &held.guild_id).await;
    let title = lang.get(&format!("bot.y6_staff_meeting_{name}_title"));
    let message = lang
        .get(&format!("bot.y6_staff_meeting_{name}"))
        .replace("{title}", &held.title);
    let link = format!("/planning?id={}", held.id);
    let notice = Notice {
        guild_id: &held.guild_id,
        user_id: "",
        kind,
        title: &title,
        message: &message,
        severity: Severity::Info,
        link: Some(&link),
        actor_id: None,
        data: None,
    };
    let mut told = Vec::with_capacity(staff.len());
    for member in staff.values() {
        told.push(member.user_id.as_str());
    }
    send_to_each(db, told, &notice, Ways::default).await;
    Ok(())
}

/// Whether nobody told it yet; it is then said to be. One that ends is over.
async fn is_mine_to_tell(
    db: &ADb,
    held: &meeting::Model,
    moment: Moment,
    now: NaiveDateTime,
) -> Result<bool, DbErr> {
    let (told_at, before, change) = match moment {
        Moment::Start => (
            Column::NotificationSentAt,
            now - TOLD_FOR,
            meeting::ActiveModel {
                notification_sent_at: Set(Some(now)),
                ..Default::default()
            },
        ),
        Moment::End => (
            Column::NotificationEndSentAt,
            held.scheduled_at + LASTS - TOLD_FOR,
            meeting::ActiveModel {
                notification_end_sent_at: Set(Some(now)),
                status: Set(MeetingStatus::Completed),
                ..Default::default()
            },
        ),
    };
    let not_told = Condition::any()
        .add(told_at.is_null())
        .add(told_at.lte(before));
    let marked = meeting::Entity::update_many()
        .set(change)
        .filter(Column::Id.eq(held.id.as_str()))
        .filter(Column::Status.eq(MeetingStatus::Scheduled))
        .filter(not_told)
        .exec(db)
        .await?;
    Ok(marked.rows_affected > 0)
}
