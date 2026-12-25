//! `POST /evaluations/generate`: works out how each member of the staff did over
//! the last days, from what the database holds.
use runique::prelude::serde_json::json;
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::Condition;

use base::{
    cache::shared_with_bot::forget_server_at_once,
    common::{database::db::now, web::response::Failure},
};
use entities_sanctions::sanction;
use entities_support::ticket;
use entities_team::{
    staff_absence as absence, staff_activity as activity, staff_evaluation as evaluation,
    staff_meeting as meeting, staff_meeting_presence as presence, staff_member,
};
use guild_core::{
    access::Own,
    features::sections::{Sections, admins_only},
    network::data_server,
};

/// The module, and its section.
const EVALUATIONS: &str = "evaluations";
const SECONDS_PER_DAY: f64 = 86_400.0;
/// What changes the trend of a score.
const NOTABLE_CHANGE: i32 = 5;

/// Evaluates the whole staff over the last `days`. A member who can't be is left
/// out.
pub async fn generate(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    days: i64,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let sections = Sections::of(db, &member, EVALUATIONS).await?;
    if !member.access.can_manage_settings() && !sections.rights(EVALUATIONS).can_configure {
        return Err(admins_only());
    }

    let data_id = data_server(db, &member.guild_id).await;
    let staff = staff_member::Entity::find()
        .filter(staff_member::Column::GuildId.eq(data_id.as_str()))
        .all(db)
        .await?;
    let mut count = 0;
    for evaluated in &staff {
        match evaluate(db, &data_id, evaluated, days).await {
            Ok(()) => count += 1,
            Err(cause) => {
                tracing::error!(error = %cause, staff = evaluated.user_id, "évaluation impossible");
            }
        }
    }
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "count": count })).into_response())
}

/// The sanctions, the tickets and the evaluations name the Discord account; the
/// rest names the member of the staff.
async fn evaluate(
    db: &ADb,
    data_id: &str,
    evaluated: &staff_member::Model,
    days: i64,
) -> Result<(), DbErr> {
    let period_end = now();
    let period_start = period_end - chrono::TimeDelta::days(days);
    let account = evaluated.user_id.as_str();

    let activity = activity::Entity::find()
        .select_only()
        .columns([
            activity::Column::MessageCount,
            activity::Column::VoiceMinutes,
        ])
        .filter(activity::Column::GuildId.eq(data_id))
        .filter(activity::Column::StaffUserId.eq(evaluated.id.as_str()))
        .filter(activity::Column::ActivityDate.between(period_start, period_end))
        .into_tuple::<(i32, i32)>()
        .all(db);
    let sanctions = sanction::Entity::find()
        .filter(sanction::Column::GuildId.eq(data_id))
        .filter(sanction::Column::ModeratorUserId.eq(account))
        .filter(sanction::Column::CreatedAt.between(period_start, period_end))
        .count(db);
    let tickets = ticket::Entity::find()
        .filter(ticket::Column::GuildId.eq(data_id))
        .filter(ticket::Column::ClaimedById.eq(account))
        .filter(ticket::Column::Status.eq(ticket::TicketStatus::Closed))
        .filter(ticket::Column::UpdatedAt.between(period_start, period_end))
        .count(db);
    let meetings = meeting::Entity::find()
        .select_only()
        .column(meeting::Column::Id)
        .filter(meeting::Column::GuildId.eq(data_id))
        .filter(meeting::Column::ScheduledAt.between(period_start, period_end))
        .into_tuple::<String>()
        .all(db);
    let absences = absence::Entity::find()
        .select_only()
        .columns([absence::Column::StartDate, absence::Column::EndDate])
        .filter(absence::Column::GuildId.eq(data_id))
        .filter(absence::Column::StaffUserId.eq(evaluated.id.as_str()))
        .filter(absence::Column::Status.eq(absence::AbsenceStatus::Approved))
        .filter(absence::Column::StartDate.lte(period_end))
        .filter(
            Condition::any()
                .add(absence::Column::EndDate.gte(period_start))
                .add(absence::Column::EndDate.is_null()),
        )
        .into_tuple::<(NaiveDateTime, Option<NaiveDateTime>)>()
        .all(db);
    let previous = evaluation::Entity::find()
        .filter(evaluation::Column::GuildId.eq(data_id))
        .filter(evaluation::Column::StaffUserId.eq(account))
        .order_by_desc(evaluation::Column::PeriodEnd)
        .one(db);
    let (activity, sanctions, tickets, meetings, absences, previous) =
        tokio::try_join!(activity, sanctions, tickets, meetings, absences, previous)?;
    let attended = presence::Entity::find()
        .filter(presence::Column::StaffUserId.eq(evaluated.id.as_str()))
        .filter(presence::Column::Status.eq(presence::PresenceStatus::Present))
        .filter(presence::Column::MeetingId.is_in(meetings.iter().map(String::as_str)))
        .count(db)
        .await? as i32;

    let total_messages: i32 = activity.iter().map(|(messages, _)| messages).sum();
    let total_voice_minutes: i32 = activity.iter().map(|(_, minutes)| minutes).sum();
    let (sanctions, tickets) = (sanctions as i32, tickets as i32);
    let meetings_total = meetings.len() as i32;
    let absence_days: f64 = absences
        .iter()
        .map(|(start, end)| {
            let start = (*start).max(period_start);
            let end = end.map_or(period_end, |end| end.min(period_end));
            let seconds = (end - start).num_milliseconds() as f64 / 1000.0;
            (seconds / SECONDS_PER_DAY).ceil()
        })
        .sum();

    let days = days as f64;
    let active_days = (days - absence_days).max(1.0);
    let messages_a_day = f64::from(total_messages) / active_days;
    let voice_a_day = f64::from(total_voice_minutes) / active_days;
    let activity_score = score((messages_a_day * 5.0).min(50.0) + voice_a_day.min(50.0));
    let moderation_score = score(f64::from(sanctions + tickets) * 5.0);
    let attendance = if meetings_total > 0 {
        f64::from(attended) / f64::from(meetings_total)
    } else {
        1.0
    };
    let presence_score = score(attendance * 60.0 + (1.0 - absence_days / days) * 40.0);
    let overall_score = rounded(
        f64::from(activity_score) * 0.4
            + f64::from(moderation_score) * 0.3
            + f64::from(presence_score) * 0.3,
    );
    let trend_delta = previous.map_or(0, |previous| overall_score - previous.overall_score);
    let trend = if trend_delta > NOTABLE_CHANGE {
        "UP"
    } else if trend_delta < -NOTABLE_CHANGE {
        "DOWN"
    } else {
        "STABLE"
    };

    evaluation::ActiveModel {
        guild_id: Set(data_id.to_string()),
        staff_user_id: Set(account.to_string()),
        period_start: Set(period_start),
        period_end: Set(period_end),
        total_messages: Set(total_messages),
        total_voice_minutes: Set(total_voice_minutes),
        sanctions_handled: Set(sanctions),
        tickets_resolved: Set(tickets),
        meetings_attended: Set(attended),
        meetings_total: Set(meetings_total),
        absence_days: Set(absence_days as i32),
        activity_score: Set(activity_score),
        moderation_score: Set(moderation_score),
        presence_score: Set(presence_score),
        overall_score: Set(overall_score),
        trend: Set(trend.to_string()),
        trend_delta: Set(trend_delta),
        ..Default::default()
    }
    .insert(db)
    .await?;
    Ok(())
}

/// Up to 100.
fn score(points: f64) -> i32 {
    rounded(points).min(100)
}

/// Halves go up, as in JavaScript.
fn rounded(points: f64) -> i32 {
    (points + 0.5).floor() as i32
}
