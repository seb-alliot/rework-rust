//! The meetings, the calls and the tasks of the staff.
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::Condition;

use super::{Period, Staff, WithMember, blacklisted, shown_member};
use entities_team::{
    staff_call as call, staff_call_invitee as invitee, staff_meeting as meeting,
    staff_meeting_presence as presence, staff_reminder as reminder, staff_task as task,
};
use guild_core::staff_rows::{Call, Invitee, Meeting, Presence, StaffMember, Task, staff_by_id};
use guild_planning_reminders::ShownReminder;
use guild_staff::by_owner;

/// The meetings read, with what is shown of each.
#[derive(Default)]
pub(super) struct Meetings {
    meetings: Vec<meeting::Model>,
    reminders: Vec<reminder::Model>,
    presences: Vec<presence::Model>,
    staff: Staff,
}

#[derive(Serialize)]
pub(super) struct MeetingInFull<'a> {
    #[serde(flatten)]
    meeting: Meeting<'a>,
    reminders: Vec<ShownReminder<'a>>,
    presences: Vec<WithMember<'a, Presence<'a>>>,
}

impl Meetings {
    pub(super) fn shown(&self) -> Vec<MeetingInFull<'_>> {
        let reminders = Reminders::by(&self.reminders, |reminder| &reminder.meeting_id);
        let presences = by_owner(&self.presences, |presence| &presence.meeting_id);
        let meetings = self.meetings.iter();
        meetings
            .map(|meeting| MeetingInFull {
                meeting: meeting.into(),
                reminders: reminders.about(&meeting.id),
                presences: presences
                    .get(meeting.id.as_str())
                    .into_iter()
                    .flatten()
                    .map(|line| WithMember::of(*line, &self.staff, &line.staff_user_id))
                    .collect(),
            })
            .collect()
    }
}

/// The calls read, with what is shown of each.
#[derive(Default)]
pub(super) struct Calls {
    calls: Vec<call::Model>,
    reminders: Vec<reminder::Model>,
    invitees: Vec<invitee::Model>,
    staff: Staff,
}

#[derive(Serialize)]
pub(super) struct CallInFull<'a> {
    #[serde(flatten)]
    call: Call<'a>,
    creator: Option<StaffMember<'a>>,
    reminders: Vec<ShownReminder<'a>>,
    invitees: Vec<WithMember<'a, Invitee<'a>>>,
}

impl Calls {
    pub(super) fn shown(&self) -> Vec<CallInFull<'_>> {
        let reminders = Reminders::by(&self.reminders, |reminder| &reminder.call_id);
        let invitees = by_owner(&self.invitees, |invitee| &invitee.call_id);
        let calls = self.calls.iter();
        calls
            .map(|call| CallInFull {
                call: call.into(),
                creator: shown_member(&self.staff, &call.creator_id),
                reminders: reminders.about(&call.id),
                invitees: invitees
                    .get(call.id.as_str())
                    .into_iter()
                    .flatten()
                    .map(|line| WithMember::of(*line, &self.staff, &line.staff_user_id))
                    .collect(),
            })
            .collect()
    }
}

/// The tasks read, with what is shown of each.
#[derive(Default)]
pub(super) struct Tasks {
    tasks: Vec<task::Model>,
    reminders: Vec<reminder::Model>,
    staff: Staff,
}

#[derive(Serialize)]
pub(super) struct TaskInFull<'a> {
    #[serde(flatten)]
    task: Task<'a>,
    assignee: Option<StaffMember<'a>>,
    creator: Option<StaffMember<'a>>,
    reminders: Vec<ShownReminder<'a>>,
}

impl Tasks {
    pub(super) fn shown(&self) -> Vec<TaskInFull<'_>> {
        let reminders = Reminders::by(&self.reminders, |reminder| &reminder.task_id);
        let tasks = self.tasks.iter();
        tasks
            .map(|task| TaskInFull {
                task: task.into(),
                assignee: shown_member(&self.staff, &task.assignee_id),
                creator: shown_member(&self.staff, &task.creator_id),
                reminders: reminders.about(&task.id),
            })
            .collect()
    }
}

/// The reminders, by what they are about.
struct Reminders<'a>(HashMap<&'a str, Vec<&'a reminder::Model>>);

impl<'a> Reminders<'a> {
    /// All of `reminders` are about something `about` tells.
    fn by(
        reminders: &'a [reminder::Model],
        about: fn(&reminder::Model) -> &Option<String>,
    ) -> Self {
        Self(by_owner(reminders, |reminder| {
            about(reminder).as_deref().unwrap_or_default()
        }))
    }

    fn about(&self, id: &str) -> Vec<ShownReminder<'a>> {
        let reminders = self.0.get(id).into_iter().flatten();
        reminders
            .map(|reminder| ShownReminder::from(*reminder))
            .collect()
    }
}

/// The meetings of the period with their reminders and who was there.
pub(super) async fn meetings(db: &ADb, period: Period<'_>) -> Result<Meetings, DbErr> {
    let meetings = meeting::Entity::find()
        .filter(meeting::Column::GuildId.eq(period.data_id))
        .filter(meeting::Column::ScheduledAt.between(period.start, period.end))
        .all(db)
        .await?;
    if meetings.is_empty() {
        return Ok(Meetings::default());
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

    Ok(Meetings {
        meetings,
        reminders,
        presences,
        staff,
    })
}

/// The calls of the period with who planned them, their reminders and who is
/// invited.
pub(super) async fn calls(db: &ADb, period: Period<'_>) -> Result<Calls, DbErr> {
    let calls = call::Entity::find()
        .filter(call::Column::GuildId.eq(period.data_id))
        .filter(call::Column::ScheduledAt.between(period.start, period.end))
        .all(db)
        .await?;
    if calls.is_empty() {
        return Ok(Calls::default());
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

    Ok(Calls {
        calls,
        reminders,
        invitees,
        staff,
    })
}

/// The tasks due in the period, and those without a date.
pub(super) async fn tasks(db: &ADb, period: Period<'_>) -> Result<Tasks, DbErr> {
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
        return Ok(Tasks::default());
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

    Ok(Tasks {
        tasks,
        reminders,
        staff,
    })
}
