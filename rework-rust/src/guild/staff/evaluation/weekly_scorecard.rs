//! `GET /staff/members/{user_id}/scorecard`: what a member of the staff did
//! over the last seven days, next to the seven before, and whether their
//! activity fell enough to worry.
use runique::chrono::TimeDelta;
use runique::prelude::Serialize;
use runique::sea_orm::QueryTrait;
use runique::{prelude::*, translation::t};
use sea_query::{Asterisk, Func};

use crate::{DIRECTORY, section_closed};
use base_database::db::now;
use base_web::response::Failure;
use entities_sanctions::sanction;
use entities_support::ticket;
use entities_team::{
    staff_activity as activity, staff_meeting as meeting, staff_meeting_presence as presence,
    staff_meeting_presence::PresenceStatus, staff_member,
};
use guild_core::{access::InGuild, features::sections::Sections, network::data_server_of};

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
    sanctions: i64,
    tickets: i64,
    meetings: i64,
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
    pub sanctions_count: i64,
    pub tickets_closed: i64,
    pub meetings_attended: i64,
    pub previous_message_count: i64,
    pub previous_voice_minutes: i64,
    pub previous_sanctions_count: i64,
    pub previous_tickets_closed: i64,
    pub previous_meetings_attended: i64,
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

    let staff_data_id = data_server_of(db, &member.guild_id, staff_member::Entity).await;
    let line = search!(staff_member::Entity =>
        GuildId eq staff_data_id.as_str(), UserId eq user_id.as_str(), asc CreatedAt)
    .into_select()
    .select_only()
    .column(staff_member::Column::Id)
    .into_tuple::<String>()
    .one(db)
    .await?;
    let Some(line) = line else {
        let why = t("api.staff_scorecard_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };

    let today = now();
    let a_week_ago = today - TimeDelta::days(7);
    let two_weeks_ago = today - TimeDelta::days(14);
    let sanction_data_id = data_server_of(db, &member.guild_id, sanction::Entity).await;
    let ticket_data_id = data_server_of(db, &member.guild_id, ticket::Entity).await;
    let who = Who {
        staff_data_id: &staff_data_id,
        sanction_data_id: &sanction_data_id,
        ticket_data_id: &ticket_data_id,
        line: &line,
        account: &user_id,
    };
    let (this_week, last_week) = both_weeks(db, &who, a_week_ago, two_weeks_ago).await?;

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

/// The member whose week is counted: their line in the staff and their Discord
/// account, with the servers their activity, their sanctions and their tickets are under.
struct Who<'a> {
    staff_data_id: &'a str,
    sanction_data_id: &'a str,
    ticket_data_id: &'a str,
    line: &'a str,
    account: &'a str,
}

/// The rows of `rows` since `a_week_ago`, then those of the week before, both by
/// `date`.
async fn counts<E: EntityTrait>(
    db: &ADb,
    rows: Select<E>,
    date: E::Column,
    a_week_ago: NaiveDateTime,
    two_weeks_ago: NaiveDateTime,
) -> Result<(i64, i64), DbErr> {
    let count = |of: Expr| Func::count(Expr::col(Asterisk)).filter(of);
    let counts = rows
        .select_only()
        .expr_as(count(date.gte(a_week_ago)), "this_week")
        .expr_as(count(date.lt(a_week_ago)), "last_week")
        .filter(date.gte(two_weeks_ago))
        .into_tuple()
        .one(db)
        .await?;
    Ok(counts.unwrap_or_default())
}

/// The last seven days, then the seven before.
async fn both_weeks(
    db: &ADb,
    who: &Who<'_>,
    a_week_ago: NaiveDateTime,
    two_weeks_ago: NaiveDateTime,
) -> Result<(Week, Week), DbErr> {
    use activity::Column::{ActivityDate, MessageCount, VoiceMinutes};
    let sum = |column: activity::Column, of: Expr| Func::sum(Expr::col(column)).filter(of);
    let activity = activity::Entity::find()
        .select_only()
        .expr_as(sum(MessageCount, ActivityDate.gte(a_week_ago)), "messages")
        .expr_as(sum(VoiceMinutes, ActivityDate.gte(a_week_ago)), "voice")
        .expr_as(
            sum(MessageCount, ActivityDate.lt(a_week_ago)),
            "messages_before",
        )
        .expr_as(
            sum(VoiceMinutes, ActivityDate.lt(a_week_ago)),
            "voice_before",
        )
        .filter(activity::Column::GuildId.eq(who.staff_data_id))
        .filter(activity::Column::StaffUserId.eq(who.line))
        .filter(ActivityDate.gte(two_weeks_ago))
        .into_tuple::<(Option<i64>, Option<i64>, Option<i64>, Option<i64>)>()
        .one(db);
    let sanctions = search!(sanction::Entity =>
        GuildId eq who.sanction_data_id, ModeratorUserId eq who.account)
    .into_select();
    let tickets =
        search!(ticket::Entity => GuildId eq who.ticket_data_id, ClosedById eq who.account)
            .into_select();
    let attended = presence::Entity::find()
        .select_only()
        .column(presence::Column::MeetingId)
        .filter(presence::Column::StaffUserId.eq(who.line))
        .filter(presence::Column::Status.eq(PresenceStatus::Present))
        .into_query();
    let meetings = meeting::Entity::find().filter(meeting::Column::Id.in_subquery(attended));
    let (sanctioned, closed, ended) = (
        sanction::Column::CreatedAt,
        ticket::Column::ClosedAt,
        meeting::Column::EndedAt,
    );
    let (activity, sanctions, tickets, meetings) = tokio::try_join!(
        activity,
        counts(db, sanctions, sanctioned, a_week_ago, two_weeks_ago),
        counts(db, tickets, closed, a_week_ago, two_weeks_ago),
        counts(db, meetings, ended, a_week_ago, two_weeks_ago),
    )?;
    let (messages, voice, messages_before, voice_before) = activity.unwrap_or_default();
    let this_week = Week {
        messages: messages.unwrap_or(0),
        voice_minutes: voice.unwrap_or(0),
        sanctions: sanctions.0,
        tickets: tickets.0,
        meetings: meetings.0,
    };
    let last_week = Week {
        messages: messages_before.unwrap_or(0),
        voice_minutes: voice_before.unwrap_or(0),
        sanctions: sanctions.1,
        tickets: tickets.1,
        meetings: meetings.1,
    };
    Ok((this_week, last_week))
}
