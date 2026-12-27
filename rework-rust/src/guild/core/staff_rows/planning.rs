//! The planning of the staff: its meetings, its calls, its tasks.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};

use base_writing::format::IsoDate;
use entities_team::{
    staff_call as call, staff_call_invitee as invitee, staff_meeting as meeting,
    staff_meeting_presence as presence, staff_task as task,
};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Meeting<'a> {
    id: &'a str,
    guild_id: &'a str,
    title: &'a str,
    description: Option<&'a str>,
    scheduled_at: IsoDate,
    ended_at: Option<IsoDate>,
    status: &'static str,
    created_by_user_id: &'a str,
    discord_message_id: Option<&'a str>,
    discord_event_id: Option<&'a str>,
    voice_channel_id: Option<&'a str>,
    notification_sent_at: Option<IsoDate>,
    notification_end_sent_at: Option<IsoDate>,
    timezone: Option<&'a str>,
    created_at: IsoDate,
    updated_at: IsoDate,
}

impl<'a> From<&'a meeting::Model> for Meeting<'a> {
    fn from(meeting: &'a meeting::Model) -> Self {
        Self {
            id: &meeting.id,
            guild_id: &meeting.guild_id,
            title: &meeting.title,
            description: meeting.description.as_deref(),
            scheduled_at: IsoDate(meeting.scheduled_at),
            ended_at: meeting.ended_at.map(IsoDate),
            status: meeting.status.db_value(),
            created_by_user_id: &meeting.created_by_user_id,
            discord_message_id: meeting.discord_message_id.as_deref(),
            discord_event_id: meeting.discord_event_id.as_deref(),
            voice_channel_id: meeting.voice_channel_id.as_deref(),
            notification_sent_at: meeting.notification_sent_at.map(IsoDate),
            notification_end_sent_at: meeting.notification_end_sent_at.map(IsoDate),
            timezone: meeting.timezone.as_deref(),
            created_at: IsoDate(meeting.created_at),
            updated_at: IsoDate(meeting.updated_at),
        }
    }
}

pub fn meeting(meeting: &meeting::Model) -> Value {
    json!(Meeting::from(meeting))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Presence<'a> {
    id: &'a str,
    meeting_id: &'a str,
    staff_user_id: &'a str,
    status: &'static str,
    check_in_at: Option<IsoDate>,
    note: Option<&'a str>,
    created_at: IsoDate,
    updated_at: IsoDate,
}

impl<'a> From<&'a presence::Model> for Presence<'a> {
    fn from(presence: &'a presence::Model) -> Self {
        Self {
            id: &presence.id,
            meeting_id: &presence.meeting_id,
            staff_user_id: &presence.staff_user_id,
            status: presence.status.db_value(),
            check_in_at: presence.check_in_at.map(IsoDate),
            note: presence.note.as_deref(),
            created_at: IsoDate(presence.created_at),
            updated_at: IsoDate(presence.updated_at),
        }
    }
}

pub fn presence(presence: &presence::Model) -> Value {
    json!(Presence::from(presence))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Call<'a> {
    id: &'a str,
    guild_id: &'a str,
    title: &'a str,
    description: Option<&'a str>,
    scheduled_at: IsoDate,
    ended_at: Option<IsoDate>,
    status: &'static str,
    creator_id: &'a str,
    channel_mode: &'a str,
    channel_type: Option<&'a str>,
    discord_channel_id: Option<&'a str>,
    is_temp_channel: bool,
    created_at: IsoDate,
    updated_at: IsoDate,
}

impl<'a> From<&'a call::Model> for Call<'a> {
    fn from(call: &'a call::Model) -> Self {
        Self {
            id: &call.id,
            guild_id: &call.guild_id,
            title: &call.title,
            description: call.description.as_deref(),
            scheduled_at: IsoDate(call.scheduled_at),
            ended_at: call.ended_at.map(IsoDate),
            status: call.status.db_value(),
            creator_id: &call.creator_id,
            channel_mode: &call.channel_mode,
            channel_type: call.channel_type.as_deref(),
            discord_channel_id: call.discord_channel_id.as_deref(),
            is_temp_channel: call.is_temp_channel,
            created_at: IsoDate(call.created_at),
            updated_at: IsoDate(call.updated_at),
        }
    }
}

pub fn call(call: &call::Model) -> Value {
    json!(Call::from(call))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Invitee<'a> {
    id: &'a str,
    call_id: &'a str,
    staff_user_id: &'a str,
    joined_at: Option<IsoDate>,
}

impl<'a> From<&'a invitee::Model> for Invitee<'a> {
    fn from(invitee: &'a invitee::Model) -> Self {
        Self {
            id: &invitee.id,
            call_id: &invitee.call_id,
            staff_user_id: &invitee.staff_user_id,
            joined_at: invitee.joined_at.map(IsoDate),
        }
    }
}

pub fn invitee(invitee: &invitee::Model) -> Value {
    json!(Invitee::from(invitee))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Task<'a> {
    id: &'a str,
    guild_id: &'a str,
    title: &'a str,
    description: Option<&'a str>,
    status: &'static str,
    priority: &'static str,
    due_date: Option<IsoDate>,
    duration_minutes: Option<i32>,
    assignee_id: &'a str,
    creator_id: &'a str,
    created_at: IsoDate,
    updated_at: IsoDate,
}

impl<'a> From<&'a task::Model> for Task<'a> {
    fn from(task: &'a task::Model) -> Self {
        Self {
            id: &task.id,
            guild_id: &task.guild_id,
            title: &task.title,
            description: task.description.as_deref(),
            status: task.status.db_value(),
            priority: task.priority.db_value(),
            due_date: task.due_date.map(IsoDate),
            duration_minutes: task.duration_minutes,
            assignee_id: &task.assignee_id,
            creator_id: &task.creator_id,
            created_at: IsoDate(task.created_at),
            updated_at: IsoDate(task.updated_at),
        }
    }
}

pub fn task(task: &task::Model) -> Value {
    json!(Task::from(task))
}
