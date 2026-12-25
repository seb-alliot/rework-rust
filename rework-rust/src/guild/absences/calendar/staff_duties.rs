//! The meetings, the calls and the tasks of the staff.
use runique::{
    prelude::{serde_json::Value, *},
    utils::aliases::ADb,
};
use sea_orm::Condition;

use super::{Period, blacklisted};
use crate::{rows, staff_by_id};
use entities_team::{
    staff_call as call, staff_call_invitee as invitee, staff_meeting as meeting,
    staff_meeting_presence as presence, staff_reminder as reminder, staff_task as task,
};
use guild_planning_reminders as planning_reminders;

/// The meetings of the period with their reminders and who was there.
pub(super) async fn meetings(db: &ADb, period: Period<'_>) -> Result<Vec<Value>, DbErr> {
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
            let presences: Vec<_> = presences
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
pub(super) async fn calls(db: &ADb, period: Period<'_>) -> Result<Vec<Value>, DbErr> {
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
            let invitees: Vec<_> = invitees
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
pub(super) async fn tasks(db: &ADb, period: Period<'_>) -> Result<Vec<Value>, DbErr> {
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
        .map(planning_reminders::reminder_as_json)
        .collect()
}
