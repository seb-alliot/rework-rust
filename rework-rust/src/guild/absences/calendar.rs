//! `/api/dashboard/guilds/{guild_id}/absences/calendar-data`: what the
//! planning shows between two dates: absences, time spent in voice, meetings,
//! calls and tasks. Each list is read alone, and comes empty when it fails.
use std::future::Future;

use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};
use sea_orm::Condition;
use sea_query::{Query as Statement, SelectStatement};

use super::{Doing, enter, rows, staff_by_id};
use crate::{
    common::{response::Failure, sent_values::date_in},
    entities::{
        staff_absence::{self as absence, AbsenceStatus},
        staff_blacklist as blacklist, staff_call as call, staff_call_invitee as invitee,
        staff_meeting as meeting, staff_meeting_presence as presence, staff_reminder as reminder,
        staff_task as task, staff_voice_session as voice_session,
    },
    guild::{access::Own, network::data_server, planning_reminders},
};

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Asked {
    start: String,
    end: String,
    /// Members of the staff, separated by commas: only what is theirs.
    staff_ids: String,
}

/// What every list is cut to.
#[derive(Clone, Copy)]
struct Period<'a> {
    data_id: &'a str,
    start: NaiveDateTime,
    end: NaiveDateTime,
    /// Nobody in particular when empty.
    staff_ids: &'a [&'a str],
}

/// `GET /absences/calendar-data?start=&end=&staffIds=`
pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    if asked.start.is_empty() || asked.end.is_empty() {
        return Err(refused("api.calendar_period_missing"));
    }
    let (Some(start), Some(end)) = (date_in(&asked.start), date_in(&asked.end)) else {
        return Err(refused("api.calendar_period_invalid"));
    };
    if end < start {
        return Err(refused("api.calendar_period_invalid"));
    }
    let data_id = data_server(db, &member.guild_id).await;
    let staff_ids: Vec<&str> = if asked.staff_ids.is_empty() {
        Vec::new()
    } else {
        asked.staff_ids.split(',').collect()
    };
    let period = Period {
        data_id: &data_id,
        start,
        end,
        staff_ids: &staff_ids,
    };

    let (absences, voice_sessions, meetings, calls, tasks) = tokio::join!(
        tolerated("absences", absences(db, period)),
        tolerated("sessions vocales", voice_sessions(db, period)),
        tolerated("réunions", meetings(db, period)),
        tolerated("appels", calls(db, period)),
        tolerated("tâches", tasks(db, period)),
    );
    Ok(Json(json!({
        "absences": absences,
        "voiceSessions": voice_sessions,
        "meetings": meetings,
        "calls": calls,
        "tasks": tasks,
    }))
    .into_response())
}

fn refused(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &t(why))
}

async fn tolerated(
    name: &str,
    list: impl Future<Output = Result<Vec<Value>, DbErr>>,
) -> Vec<Value> {
    list.await.unwrap_or_else(|error| {
        tracing::warn!(%error, list = name, "liste du planning illisible");
        Vec::new()
    })
}

/// The members of the staff under an active blacklisting: the planning shows
/// nothing of theirs.
pub(super) fn blacklisted() -> SelectStatement {
    Statement::select()
        .column(blacklist::Column::StaffUserId)
        .from(blacklist::Entity)
        .and_where(blacklist::Column::IsActive.eq(true))
        .to_owned()
}

/// The absences that touch the period, unless refused, canceled or ended.
async fn absences(db: &ADb, period: Period<'_>) -> Result<Vec<Value>, DbErr> {
    let mut absences = absence::Entity::find()
        .filter(absence::Column::GuildId.eq(period.data_id))
        .filter(absence::Column::Status.is_in([
            AbsenceStatus::Approved,
            AbsenceStatus::Acknowledged,
            AbsenceStatus::Pending,
        ]))
        .filter(absence::Column::StartDate.lte(period.end))
        .filter(
            Condition::any()
                .add(absence::Column::EndDate.gte(period.start))
                .add(absence::Column::IsIndefinite.eq(true)),
        )
        .filter(absence::Column::StaffUserId.not_in_subquery(blacklisted()));
    if !period.staff_ids.is_empty() {
        absences =
            absences.filter(absence::Column::StaffUserId.is_in(period.staff_ids.iter().copied()));
    }
    let absences = absences.all(db).await?;
    let staff = staff_by_id(
        db,
        absences
            .iter()
            .map(|absence| absence.staff_user_id.as_str()),
    )
    .await?;
    Ok(absences
        .iter()
        .map(|absence| {
            let mut shown = rows::absence(absence);
            shown["staffMember"] = staff
                .get(&absence.staff_user_id)
                .map(rows::staff_member)
                .into();
            shown
        })
        .collect())
}

async fn voice_sessions(db: &ADb, period: Period<'_>) -> Result<Vec<Value>, DbErr> {
    let mut sessions = voice_session::Entity::find()
        .filter(voice_session::Column::GuildId.eq(period.data_id))
        .filter(voice_session::Column::JoinedAt.between(period.start, period.end))
        .filter(voice_session::Column::StaffUserId.not_in_subquery(blacklisted()));
    if !period.staff_ids.is_empty() {
        sessions = sessions
            .filter(voice_session::Column::StaffUserId.is_in(period.staff_ids.iter().copied()));
    }
    let sessions = sessions.all(db).await?;
    let staff = staff_by_id(
        db,
        sessions
            .iter()
            .map(|session| session.staff_user_id.as_str()),
    )
    .await?;
    Ok(sessions
        .iter()
        .map(|session| {
            let mut shown = rows::voice_session(session);
            shown["staffMember"] = staff
                .get(&session.staff_user_id)
                .map(rows::staff_member)
                .into();
            shown
        })
        .collect())
}

/// The meetings of the period with their reminders and who was there.
async fn meetings(db: &ADb, period: Period<'_>) -> Result<Vec<Value>, DbErr> {
    let meetings = meeting::Entity::find()
        .filter(meeting::Column::GuildId.eq(period.data_id))
        .filter(meeting::Column::ScheduledAt.between(period.start, period.end))
        .all(db)
        .await?;
    if meetings.is_empty() {
        return Ok(Vec::new());
    }
    let ids = || meetings.iter().map(|meeting| meeting.id.as_str());
    let (reminders, presences) = tokio::try_join!(
        reminder::Entity::find()
            .filter(reminder::Column::MeetingId.is_in(ids()))
            .all(db),
        presence::Entity::find()
            .filter(presence::Column::MeetingId.is_in(ids()))
            .filter(presence::Column::StaffUserId.not_in_subquery(blacklisted()))
            .all(db),
    )?;
    let staff = staff_by_id(
        db,
        presences
            .iter()
            .map(|presence| presence.staff_user_id.as_str()),
    )
    .await?;

    Ok(meetings
        .iter()
        .map(|meeting| {
            let presences: Vec<Value> = presences
                .iter()
                .filter(|presence| presence.meeting_id == meeting.id)
                .map(|presence| {
                    let mut shown = rows::presence(presence);
                    shown["staffMember"] = staff
                        .get(&presence.staff_user_id)
                        .map(rows::staff_member)
                        .into();
                    shown
                })
                .collect();
            let mut shown = rows::meeting(meeting);
            shown["reminders"] =
                reminders_of(&reminders, |reminder| &reminder.meeting_id, &meeting.id);
            shown["presences"] = presences.into();
            shown
        })
        .collect())
}

/// The calls of the period with who planned them, their reminders and who is
/// invited.
async fn calls(db: &ADb, period: Period<'_>) -> Result<Vec<Value>, DbErr> {
    let calls = call::Entity::find()
        .filter(call::Column::GuildId.eq(period.data_id))
        .filter(call::Column::ScheduledAt.between(period.start, period.end))
        .all(db)
        .await?;
    if calls.is_empty() {
        return Ok(Vec::new());
    }
    let ids = || calls.iter().map(|call| call.id.as_str());
    let (reminders, invitees) = tokio::try_join!(
        reminder::Entity::find()
            .filter(reminder::Column::CallId.is_in(ids()))
            .all(db),
        invitee::Entity::find()
            .filter(invitee::Column::CallId.is_in(ids()))
            .all(db),
    )?;
    let people = calls.iter().map(|call| call.creator_id.as_str()).chain(
        invitees
            .iter()
            .map(|invitee| invitee.staff_user_id.as_str()),
    );
    let staff = staff_by_id(db, people).await?;

    Ok(calls
        .iter()
        .map(|call| {
            let invitees: Vec<Value> = invitees
                .iter()
                .filter(|invitee| invitee.call_id == call.id)
                .map(|invitee| {
                    let mut shown = rows::invitee(invitee);
                    shown["staffMember"] = staff
                        .get(&invitee.staff_user_id)
                        .map(rows::staff_member)
                        .into();
                    shown
                })
                .collect();
            let mut shown = rows::call(call);
            shown["creator"] = staff.get(&call.creator_id).map(rows::staff_member).into();
            shown["reminders"] = reminders_of(&reminders, |reminder| &reminder.call_id, &call.id);
            shown["invitees"] = invitees.into();
            shown
        })
        .collect())
}

/// The tasks due in the period, and those without a date.
async fn tasks(db: &ADb, period: Period<'_>) -> Result<Vec<Value>, DbErr> {
    let mut tasks = task::Entity::find()
        .filter(task::Column::GuildId.eq(period.data_id))
        .filter(
            Condition::any()
                .add(task::Column::DueDate.between(period.start, period.end))
                .add(task::Column::DueDate.is_null()),
        )
        .filter(task::Column::AssigneeId.not_in_subquery(blacklisted()));
    if !period.staff_ids.is_empty() {
        tasks = tasks.filter(task::Column::AssigneeId.is_in(period.staff_ids.iter().copied()));
    }
    let tasks = tasks.all(db).await?;
    if tasks.is_empty() {
        return Ok(Vec::new());
    }
    let people = tasks
        .iter()
        .flat_map(|task| [task.assignee_id.as_str(), task.creator_id.as_str()]);
    let (reminders, staff) = tokio::try_join!(
        reminder::Entity::find()
            .filter(reminder::Column::TaskId.is_in(tasks.iter().map(|task| task.id.as_str())))
            .all(db),
        staff_by_id(db, people),
    )?;

    Ok(tasks
        .iter()
        .map(|task| {
            let mut shown = rows::task(task);
            shown["assignee"] = staff.get(&task.assignee_id).map(rows::staff_member).into();
            shown["creator"] = staff.get(&task.creator_id).map(rows::staff_member).into();
            shown["reminders"] = reminders_of(&reminders, |reminder| &reminder.task_id, &task.id);
            shown
        })
        .collect())
}

/// The reminders that are about `id`, `about` telling what each one is about.
fn reminders_of(
    reminders: &[reminder::Model],
    about: fn(&reminder::Model) -> &Option<String>,
    id: &str,
) -> Value {
    reminders
        .iter()
        .filter(|reminder| about(reminder).as_deref() == Some(id))
        .map(planning_reminders::shown)
        .collect()
}
