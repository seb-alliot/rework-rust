//! `GET /staff/members/{user_id}/scorecard`: what a member of the staff did
//! over the last seven days, next to the seven before, and whether their
//! activity fell enough to worry.
use chrono::TimeDelta;
use runique::prelude::Serialize;
use runique::{prelude::*, translation::t, utils::aliases::ADb};
use sea_orm::Condition;

use crate::{DIRECTORY, section_closed};
use base::common::{database::db::now, web::response::Failure};
use entities_sanctions::sanction;
use entities_support::ticket;
use entities_team::{
    staff_activity as activity, staff_meeting as meeting, staff_meeting_presence as presence,
    staff_meeting_presence::PresenceStatus, staff_member,
};
use guild_core::{access::InGuild, features::sections::Sections, network::data_server};

/// What a full week looks like: each one is worth 100.
const MESSAGES_EXPECTED: f64 = 300.0;
const VOICE_MINUTES_EXPECTED: f64 = 120.0;
const SANCTIONS_EXPECTED: f64 = 5.0;
const TICKETS_EXPECTED: f64 = 5.0;
/// Below this score the week before, a fall says nothing.
const ACTIVE_FROM: f64 = 30.0;
/// The fall, in percent, that tells of a burnout.
const WORRYING_FALL: f64 = 60.0;

#[derive(Deserialize)]
pub struct MemberInPath {
    pub user_id: String,
}

/// What a member did between two dates.
struct Week {
    messages: i64,
    voice_minutes: i64,
    sanctions: u64,
    tickets: u64,
    meetings: u64,
}

/// The four scores of a week, each out of 100.
struct Scores {
    messages: f64,
    voice: f64,
    moderation: f64,
    support: f64,
}

impl Week {
    fn scores(&self) -> Scores {
        let out_of = |done: f64, expected: f64| (done / expected * 100.0).round().min(100.0);
        Scores {
            messages: out_of(self.messages as f64, MESSAGES_EXPECTED),
            voice: out_of(self.voice_minutes as f64, VOICE_MINUTES_EXPECTED),
            moderation: out_of(self.sanctions as f64, SANCTIONS_EXPECTED),
            support: out_of(self.tickets as f64, TICKETS_EXPECTED),
        }
    }
}

impl Scores {
    fn mean(&self) -> f64 {
        (self.messages + self.voice + self.moderation + self.support) / 4.0
    }
}

#[derive(Serialize)]
pub struct ScorecardAnswer {
    pub scorecard: WeekOfStaffMember,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeekOfStaffMember {
    pub message_count: i64,
    pub voice_minutes: i64,
    pub sanctions_count: u64,
    pub tickets_closed: u64,
    pub meetings_attended: u64,
    pub previous_message_count: i64,
    pub previous_voice_minutes: i64,
    pub previous_sanctions_count: u64,
    pub previous_tickets_closed: u64,
    pub previous_meetings_attended: u64,
    pub scores: WeekScores,
    pub burnout_risk: bool,
    pub activity_drop_percent: i64,
}

#[derive(Serialize)]
pub struct WeekScores {
    pub messages: i64,
    pub voice: i64,
    pub moderation: i64,
    pub support: i64,
    pub overall: i64,
}

/// `GET /staff/members/{user_id}/scorecard`: one's own, or a colleague's for
/// who reads the directory.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(MemberInPath { user_id }): Path<MemberInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let open = Sections::of(db, &member, DIRECTORY).await?;
    let sees = user_id == member.session.user_id
        || member.access.can_manage_settings()
        || open.rights(DIRECTORY).can_view;
    if !sees {
        return Err(section_closed());
    }

    let data_id = data_server(db, &member.guild_id).await;
    let line = staff_member::Entity::find()
        .select_only()
        .column(staff_member::Column::Id)
        .filter(staff_member::Column::GuildId.eq(data_id.as_str()))
        .filter(staff_member::Column::UserId.eq(user_id.as_str()))
        .order_by_asc(staff_member::Column::CreatedAt)
        .into_tuple::<String>()
        .one(db)
        .await?;
    let Some(line) = line else {
        let why = t("api.staff_scorecard_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    let attended: Vec<String> = presence::Entity::find()
        .select_only()
        .column(presence::Column::MeetingId)
        .filter(presence::Column::StaffUserId.eq(line.as_str()))
        .filter(presence::Column::Status.eq(PresenceStatus::Present))
        .into_tuple()
        .all(db)
        .await?;

    let today = now();
    let a_week_ago = today - TimeDelta::days(7);
    let two_weeks_ago = today - TimeDelta::days(14);
    let who = Who {
        data_id: &data_id,
        line: &line,
        account: &user_id,
        attended: &attended,
    };
    let (this_week, last_week) = tokio::try_join!(
        week(db, &who, a_week_ago, None),
        week(db, &who, two_weeks_ago, Some(a_week_ago)),
    )?;

    let scores = this_week.scores();
    let overall = scores.mean().round();
    // The week before is compared without rounding, as the bot does.
    let overall_before = last_week.scores().mean();
    let fall = if overall_before >= ACTIVE_FROM {
        ((overall_before - overall) / overall_before * 100.0).round()
    } else {
        0.0
    };

    Ok(Json(ScorecardAnswer {
        scorecard: WeekOfStaffMember {
            message_count: this_week.messages,
            voice_minutes: this_week.voice_minutes,
            sanctions_count: this_week.sanctions,
            tickets_closed: this_week.tickets,
            meetings_attended: this_week.meetings,
            previous_message_count: last_week.messages,
            previous_voice_minutes: last_week.voice_minutes,
            previous_sanctions_count: last_week.sanctions,
            previous_tickets_closed: last_week.tickets,
            previous_meetings_attended: last_week.meetings,
            scores: WeekScores {
                messages: scores.messages as i64,
                voice: scores.voice as i64,
                moderation: scores.moderation as i64,
                support: scores.support as i64,
                overall: overall as i64,
            },
            burnout_risk: fall >= WORRYING_FALL,
            activity_drop_percent: fall.max(0.0) as i64,
        },
    })
    .into_response())
}

/// The member whose week is counted: their line in the staff, their Discord
/// account, and the meetings they were present at.
struct Who<'a> {
    data_id: &'a str,
    line: &'a str,
    account: &'a str,
    attended: &'a [String],
}

/// `column` from `from` on, and before `before` when there is one.
fn column_within<C: ColumnTrait>(
    column: C,
    from: NaiveDateTime,
    before: Option<NaiveDateTime>,
) -> Condition {
    let since = Condition::all().add(column.gte(from));
    match before {
        Some(before) => since.add(column.lt(before)),
        None => since,
    }
}

async fn week(
    db: &ADb,
    who: &Who<'_>,
    from: NaiveDateTime,
    before: Option<NaiveDateTime>,
) -> Result<Week, DbErr> {
    let activity = activity::Entity::find()
        .select_only()
        .column_as(activity::Column::MessageCount.sum(), "messages")
        .column_as(activity::Column::VoiceMinutes.sum(), "voice_minutes")
        .filter(activity::Column::GuildId.eq(who.data_id))
        .filter(activity::Column::StaffUserId.eq(who.line))
        .filter(column_within(activity::Column::ActivityDate, from, before))
        .into_tuple::<(Option<i64>, Option<i64>)>()
        .one(db);
    let sanctions = sanction::Entity::find()
        .filter(sanction::Column::GuildId.eq(who.data_id))
        .filter(sanction::Column::ModeratorUserId.eq(who.account))
        .filter(column_within(sanction::Column::CreatedAt, from, before))
        .count(db);
    let tickets = ticket::Entity::find()
        .filter(ticket::Column::GuildId.eq(who.data_id))
        .filter(ticket::Column::ClosedById.eq(who.account))
        .filter(column_within(ticket::Column::ClosedAt, from, before))
        .count(db);
    let meetings = async {
        if who.attended.is_empty() {
            return Ok(0);
        }
        meeting::Entity::find()
            .filter(meeting::Column::Id.is_in(who.attended.iter().map(String::as_str)))
            .filter(column_within(meeting::Column::EndedAt, from, before))
            .count(db)
            .await
    };
    let (activity, sanctions, tickets, meetings) =
        tokio::try_join!(activity, sanctions, tickets, meetings)?;
    let (messages, voice_minutes) = activity.unwrap_or_default();
    Ok(Week {
        messages: messages.unwrap_or(0),
        voice_minutes: voice_minutes.unwrap_or(0),
        sanctions,
        tickets,
        meetings,
    })
}
