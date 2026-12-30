//! What each member of the staff did over the last days, for their evaluation.
use runique::prelude::*;
use runique::sea_orm::Condition;

use base_database::db::now;
use entities_sanctions::sanction;
use entities_support::ticket;
use entities_team::{
    staff_absence as absence, staff_activity as activity, staff_evaluation as evaluation,
    staff_meeting as meeting, staff_meeting_presence as presence,
};
use guild_core::network::{data_server, data_server_of};

const SECONDS_PER_DAY: f64 = 86_400.0;

/// The days evaluated.
pub(super) struct Period {
    pub days: i64,
    pub start: NaiveDateTime,
    pub end: NaiveDateTime,
}

impl Period {
    pub fn of_last(days: i64) -> Self {
        let end = now();
        Self {
            days,
            start: end - runique::chrono::TimeDelta::days(days),
            end,
        }
    }

    /// The days an absence takes from the period, begun ones counted whole.
    fn days_away(&self, start: NaiveDateTime, end: Option<NaiveDateTime>) -> f64 {
        let start = start.max(self.start);
        let end = end.map_or(self.end, |end| end.min(self.end));
        let seconds = (end - start).num_milliseconds() as f64 / 1000.0;
        (seconds / SECONDS_PER_DAY).ceil()
    }
}

/// What a member of the staff did over the period.
pub(super) struct Done {
    pub messages: i32,
    pub voice_minutes: i32,
    pub sanctions: i32,
    pub tickets: i32,
    pub meetings_attended: i32,
    pub meetings_total: i32,
    pub absence_days: f64,
    /// The overall score of their last evaluation.
    pub previous_score: Option<i32>,
}

fn lines(staff: &[(String, String)]) -> impl Iterator<Item = &str> {
    staff.iter().map(|(line, _)| line.as_str())
}

fn accounts(staff: &[(String, String)]) -> impl Iterator<Item = &str> {
    staff.iter().map(|(_, account)| account.as_str())
}

/// What each of the `staff` did, in the same order: one read of each table for
/// everyone. The sanctions, the tickets and the evaluations name the Discord
/// account; the rest names the member of the staff.
pub(super) async fn done_by(
    db: &ADb,
    guild_id: &str,
    staff: &[(String, String)],
    period: &Period,
) -> Result<Vec<Done>, DbErr> {
    if staff.is_empty() {
        return Ok(Vec::new());
    }
    let data_id = data_server(db, guild_id).await;
    let staff_data_id = data_server_of(db, guild_id, activity::Entity).await;
    let sanction_data_id = data_server_of(db, guild_id, sanction::Entity).await;
    let ticket_data_id = data_server_of(db, guild_id, ticket::Entity).await;
    let (activity, sanctions, tickets, meetings, absences, previous) = tokio::try_join!(
        activity_of(db, &staff_data_id, staff, period),
        sanctions_of(db, &sanction_data_id, staff, period),
        tickets_of(db, &ticket_data_id, staff, period),
        meetings_held(db, &data_id, period),
        absences_of(db, &data_id, staff, period),
        last_scores_of(db, &staff_data_id, staff),
    )?;
    let attended = presence::Entity::find()
        .select_only()
        .column(presence::Column::StaffUserId)
        .column_as(presence::Column::Id.count(), "count")
        .filter(presence::Column::StaffUserId.is_in(lines(staff)))
        .filter(presence::Column::Status.eq(presence::PresenceStatus::Present))
        .filter(presence::Column::MeetingId.is_in(meetings.iter().map(String::as_str)))
        .group_by(presence::Column::StaffUserId)
        .into_tuple::<(String, i64)>()
        .all(db)
        .await?;

    let activity: HashMap<String, (i64, i64)> = activity
        .into_iter()
        .map(|(line, messages, minutes)| (line, (messages, minutes)))
        .collect();
    let [sanctions, tickets, attended] =
        [sanctions, tickets, attended].map(HashMap::<String, i64>::from_iter);
    let previous: HashMap<String, i32> = previous.into_iter().collect();
    let mut days_away: HashMap<String, Vec<f64>> = HashMap::new();
    for (line, start, end) in absences {
        let away = period.days_away(start, end);
        days_away.entry(line).or_default().push(away);
    }
    let count_of = |counts: &HashMap<String, i64>, whose: &str| {
        counts.get(whose).map_or(0, |count| *count as i32)
    };
    let done = staff.iter().map(|(line, account)| {
        let (messages, voice_minutes) = activity.get(line).copied().unwrap_or_default();
        Done {
            messages: messages as i32,
            voice_minutes: voice_minutes as i32,
            sanctions: count_of(&sanctions, account),
            tickets: count_of(&tickets, account),
            meetings_attended: count_of(&attended, line),
            meetings_total: meetings.len() as i32,
            absence_days: days_away.get(line).into_iter().flatten().sum(),
            previous_score: previous.get(account).copied(),
        }
    });
    Ok(done.collect())
}

/// Their messages and their minutes in voice channels.
async fn activity_of(
    db: &ADb,
    data_id: &str,
    staff: &[(String, String)],
    period: &Period,
) -> Result<Vec<(String, i64, i64)>, DbErr> {
    activity::Entity::find()
        .select_only()
        .column(activity::Column::StaffUserId)
        .column_as(activity::Column::MessageCount.sum(), "messages")
        .column_as(activity::Column::VoiceMinutes.sum(), "voice_minutes")
        .filter(activity::Column::GuildId.eq(data_id))
        .filter(activity::Column::StaffUserId.is_in(lines(staff)))
        .filter(activity::Column::ActivityDate.between(period.start, period.end))
        .group_by(activity::Column::StaffUserId)
        .into_tuple::<(String, i64, i64)>()
        .all(db)
        .await
}

/// How many sanctions each one gave.
async fn sanctions_of(
    db: &ADb,
    data_id: &str,
    staff: &[(String, String)],
    period: &Period,
) -> Result<Vec<(String, i64)>, DbErr> {
    sanction::Entity::find()
        .select_only()
        .column(sanction::Column::ModeratorUserId)
        .column_as(sanction::Column::Id.count(), "count")
        .filter(sanction::Column::GuildId.eq(data_id))
        .filter(sanction::Column::ModeratorUserId.is_in(accounts(staff)))
        .filter(sanction::Column::CreatedAt.between(period.start, period.end))
        .group_by(sanction::Column::ModeratorUserId)
        .into_tuple::<(String, i64)>()
        .all(db)
        .await
}

/// How many tickets each one had closed.
async fn tickets_of(
    db: &ADb,
    data_id: &str,
    staff: &[(String, String)],
    period: &Period,
) -> Result<Vec<(String, i64)>, DbErr> {
    ticket::Entity::find()
        .select_only()
        .column(ticket::Column::ClaimedById)
        .column_as(ticket::Column::Id.count(), "count")
        .filter(ticket::Column::GuildId.eq(data_id))
        .filter(ticket::Column::ClaimedById.is_in(accounts(staff)))
        .filter(ticket::Column::Status.eq(ticket::TicketStatus::Closed))
        .filter(ticket::Column::UpdatedAt.between(period.start, period.end))
        .group_by(ticket::Column::ClaimedById)
        .into_tuple::<(String, i64)>()
        .all(db)
        .await
}

/// The meetings held.
async fn meetings_held(db: &ADb, data_id: &str, period: &Period) -> Result<Vec<String>, DbErr> {
    search!(meeting::Entity => GuildId eq data_id, ScheduledAt range (period.start, period.end))
        .into_select()
        .select_only()
        .column(meeting::Column::Id)
        .into_tuple::<String>()
        .all(db)
        .await
}

/// The absences granted.
async fn absences_of(
    db: &ADb,
    data_id: &str,
    staff: &[(String, String)],
    period: &Period,
) -> Result<Vec<(String, NaiveDateTime, Option<NaiveDateTime>)>, DbErr> {
    absence::Entity::find()
        .select_only()
        .columns([
            absence::Column::StaffUserId,
            absence::Column::StartDate,
            absence::Column::EndDate,
        ])
        .filter(absence::Column::GuildId.eq(data_id))
        .filter(absence::Column::StaffUserId.is_in(lines(staff)))
        .filter(absence::Column::Status.eq(absence::AbsenceStatus::Approved))
        .filter(absence::Column::StartDate.lte(period.end))
        .filter(
            Condition::any()
                .add(absence::Column::EndDate.gte(period.start))
                .add(absence::Column::EndDate.is_null()),
        )
        .into_tuple::<(String, NaiveDateTime, Option<NaiveDateTime>)>()
        .all(db)
        .await
}

/// The overall score of the last evaluation of each one.
async fn last_scores_of(
    db: &ADb,
    data_id: &str,
    staff: &[(String, String)],
) -> Result<Vec<(String, i32)>, DbErr> {
    evaluation::Entity::find()
        .select_only()
        .columns([
            evaluation::Column::StaffUserId,
            evaluation::Column::OverallScore,
        ])
        .filter(evaluation::Column::GuildId.eq(data_id))
        .filter(evaluation::Column::StaffUserId.is_in(accounts(staff)))
        .distinct_on([evaluation::Column::StaffUserId])
        .order_by_asc(evaluation::Column::StaffUserId)
        .order_by_desc(evaluation::Column::PeriodEnd)
        .into_tuple::<(String, i32)>()
        .all(db)
        .await
}
