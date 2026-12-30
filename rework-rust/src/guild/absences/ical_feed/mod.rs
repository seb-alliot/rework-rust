//! `GET /api/public/planning/{file}`: the planning of a member of the staff, for the
//! calendar they gave their link to. The link alone opens it, as long as the member is
//! in the staff and hasn't renewed it.
mod calendar_file;

use runique::chrono::TimeDelta;
use runique::sea_orm::{Condition, QueryTrait};
use runique::{prelude::*, translation::t};

use super::ical_link::{Named, named_by};
use base_database::db::now;
use base_discord_people::identities;
use base_settings::SETTINGS;
use base_web::{limits::rate_limiter, response::Failure};
use calendar_file::{CalendarEvent, written};
use entities_team::{
    staff_absence::{self as absence, AbsenceStatus},
    staff_call as call, staff_call_invitee as invitee,
    staff_meeting::{self as meeting, MeetingStatus},
    staff_member,
    staff_task::{self as task, TaskStatus},
};
use guild_core::{
    language,
    network::{data_server, data_server_of},
    public_page::USUAL_SERVER_NAME,
};

const PAST: TimeDelta = TimeDelta::days(30);
const COMING: TimeDelta = TimeDelta::days(120);
/// What a meeting without an end lasts.
const MEETING_LENGTH: TimeDelta = TimeDelta::hours(1);
/// Only the name of the server is read.
const ICON_SIZE: u16 = 64;

const KEPT: [(&str, &str); 2] = [
    ("content-type", "text/calendar; charset=utf-8"),
    ("cache-control", "private, max-age=300"),
];

/// Calendars read again every few hours: thirty times in five minutes is plenty.
static READS: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(30, 300));

#[derive(Deserialize)]
pub struct FileInPath {
    file: String,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    Path(FileInPath { file }): Path<FileInPath>,
) -> Result<Response, Failure> {
    let named = file
        .strip_suffix(".ics")
        .and_then(|token| named_by(token, &SETTINGS.jwt_secret));
    let Some(named) = named else {
        return Ok(unknown_link());
    };
    if !READS.is_allowed(&file) {
        let why = t("api.too_many_requests").into_owned();
        return Ok((StatusCode::TOO_MANY_REQUESTS, why).into_response());
    }

    let db = &engine.db;
    let Some(staff_id) = reader(db, &named).await? else {
        return Ok(unknown_link());
    };
    let data_id = data_server(db, &named.guild_id).await;
    let events = planned(db, &named.guild_id, &data_id, &staff_id).await?;
    let server = identities::of_server(&named.guild_id, ICON_SIZE).await;
    let server = server.map(|(name, _)| name).filter(|name| !name.is_empty());
    let server = server.as_deref().unwrap_or(USUAL_SERVER_NAME);
    let calendar = written(&format!("Planning · {server}"), &events, now());
    Ok((KEPT, calendar).into_response())
}

fn unknown_link() -> Response {
    let why = t("api.planning_link_invalid").into_owned();
    (StatusCode::NOT_FOUND, why).into_response()
}

/// The line of who the link names; `None` once they left the staff or renewed it.
async fn reader(db: &ADb, named: &Named) -> Result<Option<String>, DbErr> {
    let data_id = data_server_of(db, &named.guild_id, staff_member::Entity).await;
    search!(staff_member::Entity =>
        GuildId eq data_id,
        UserId eq named.user_id.as_str(),
        IcalTokenVersion eq named.version)
    .into_select()
    .select_only()
    .column(staff_member::Column::Id)
    .into_tuple()
    .one(db)
    .await
}

/// The meetings of the staff, and the calls, the tasks and the absences of `staff_id`.
async fn planned(
    db: &ADb,
    guild_id: &str,
    data_id: &str,
    staff_id: &str,
) -> Result<Vec<CalendarEvent>, DbErr> {
    let (from, to) = (now() - PAST, now() + COMING);
    let invited = invitee::Entity::find()
        .select_only()
        .column(invitee::Column::CallId)
        .filter(invitee::Column::StaffUserId.eq(staff_id))
        .into_query();
    let theirs = Condition::any()
        .add(call::Column::CreatorId.eq(staff_id))
        .add(call::Column::Id.in_subquery(invited));
    let not_over = Condition::any()
        .add(absence::Column::EndDate.gte(from))
        .add(absence::Column::IsIndefinite.eq(true));
    let standing = [
        AbsenceStatus::Approved,
        AbsenceStatus::Acknowledged,
        AbsenceStatus::Pending,
    ];
    let (meetings, calls, tasks, absences) = tokio::try_join!(
        search!(meeting::Entity =>
            GuildId eq data_id, ScheduledAt gte from, ScheduledAt lte to,
            Status ne MeetingStatus::Canceled)
        .all(db),
        search!(call::Entity => GuildId eq data_id, ScheduledAt gte from, ScheduledAt lte to)
            .filter(theirs)
            .all(db),
        search!(task::Entity =>
            GuildId eq data_id, AssigneeId eq staff_id, Status ne TaskStatus::Completed,
            DueDate gte from, DueDate lte to)
        .all(db),
        search!(absence::Entity =>
            GuildId eq data_id, StaffUserId eq staff_id, StartDate lte to)
        .filter(absence::Column::Status.is_in(standing))
        .filter(not_over)
        .all(db),
    )?;

    // A calendar doesn't say which language it reads: the server's.
    let lang = language::spoken_on(db, guild_id).await;
    let (task_named, away) = (
        lang.get("api.planning_task"),
        lang.get("api.planning_absence"),
    );
    let mut events = Vec::new();
    events.extend(meetings.into_iter().map(|meeting| {
        CalendarEvent {
            id: format!("meeting-{}", meeting.id),
            start: meeting.scheduled_at,
            end: Some(
                meeting
                    .ended_at
                    .unwrap_or(meeting.scheduled_at + MEETING_LENGTH),
            ),
            is_all_day: false,
            title: meeting.title,
            description: meeting.description,
        }
    }));
    events.extend(calls.into_iter().map(|call| CalendarEvent {
        id: format!("call-{}", call.id),
        start: call.scheduled_at,
        end: call.ended_at,
        is_all_day: false,
        title: call.title,
        description: call.description,
    }));
    events.extend(tasks.into_iter().filter_map(|task| {
        let start = task.due_date?;
        let minutes = task.duration_minutes.filter(|minutes| *minutes != 0);
        Some(CalendarEvent {
            id: format!("task-{}", task.id),
            start,
            end: minutes.map(|minutes| start + TimeDelta::minutes(i64::from(minutes))),
            is_all_day: false,
            title: task_named.replace("{}", &task.title),
            description: task.description,
        })
    }));
    events.extend(absences.into_iter().map(|absence| CalendarEvent {
        id: format!("absence-{}", absence.id),
        start: absence.start_date,
        // The day after the last one.
        end: absence.end_date.map(|end| end + TimeDelta::days(1)),
        is_all_day: true,
        title: if absence.kind.is_empty() {
            away.to_string()
        } else {
            format!("{away} ({})", absence.kind)
        },
        // Why stays on the dashboard: another calendar has no use for it.
        description: None,
    }));
    Ok(events)
}
