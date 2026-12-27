//! The staff itself: its members, their absences, their time in voice channels.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};

use base_writing::format::IsoDate;
use entities_team::{staff_absence as absence, staff_member, staff_voice_session as voice_session};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Absence<'a> {
    id: &'a str,
    guild_id: &'a str,
    staff_user_id: &'a str,
    start_date: IsoDate,
    end_date: Option<IsoDate>,
    reason: &'a str,
    #[serde(rename = "type")]
    kind: &'a str,
    message: Option<&'a str>,
    is_indefinite: bool,
    notify_on_mention: bool,
    status: &'static str,
    is_void: bool,
    superior_user_id: Option<&'a str>,
    superior_notified_at: Option<IsoDate>,
    decision_by_user_id: Option<&'a str>,
    decision_note: Option<&'a str>,
    decided_at: Option<IsoDate>,
    ended_by_user_id: Option<&'a str>,
    ended_at: Option<IsoDate>,
    created_at: IsoDate,
    updated_at: IsoDate,
}

impl<'a> From<&'a absence::Model> for Absence<'a> {
    fn from(absence: &'a absence::Model) -> Self {
        Self {
            id: &absence.id,
            guild_id: &absence.guild_id,
            staff_user_id: &absence.staff_user_id,
            start_date: IsoDate(absence.start_date),
            end_date: absence.end_date.map(IsoDate),
            reason: &absence.reason,
            kind: &absence.kind,
            message: absence.message.as_deref(),
            is_indefinite: absence.is_indefinite,
            notify_on_mention: absence.notify_on_mention,
            status: absence.status.db_value(),
            is_void: absence.is_void,
            superior_user_id: absence.superior_user_id.as_deref(),
            superior_notified_at: absence.superior_notified_at.map(IsoDate),
            decision_by_user_id: absence.decision_by_user_id.as_deref(),
            decision_note: absence.decision_note.as_deref(),
            decided_at: absence.decided_at.map(IsoDate),
            ended_by_user_id: absence.ended_by_user_id.as_deref(),
            ended_at: absence.ended_at.map(IsoDate),
            created_at: IsoDate(absence.created_at),
            updated_at: IsoDate(absence.updated_at),
        }
    }
}

pub fn absence(absence: &absence::Model) -> Value {
    json!(Absence::from(absence))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StaffMember<'a> {
    id: &'a str,
    guild_id: &'a str,
    user_id: &'a str,
    grade: &'a str,
    joined_staff_at: IsoDate,
    current_role_started_at: IsoDate,
    user_tag: Option<&'a str>,
    username: Option<&'a str>,
    display_name: Option<&'a str>,
    avatar_url: Option<&'a str>,
    is_tutor: bool,
    general_clearance_id: Option<&'a str>,
    pole_clearances: &'a Value,
    ical_token_version: i32,
    suspended_at: Option<IsoDate>,
    suspended_reason: Option<&'a str>,
    suspended_by_id: Option<&'a str>,
    created_at: IsoDate,
    updated_at: IsoDate,
}

impl<'a> From<&'a staff_member::Model> for StaffMember<'a> {
    fn from(member: &'a staff_member::Model) -> Self {
        Self {
            id: &member.id,
            guild_id: &member.guild_id,
            user_id: &member.user_id,
            grade: &member.grade,
            joined_staff_at: IsoDate(member.joined_staff_at),
            current_role_started_at: IsoDate(member.current_role_started_at),
            user_tag: member.user_tag.as_deref(),
            username: member.username.as_deref(),
            display_name: member.display_name.as_deref(),
            avatar_url: member.avatar_url.as_deref(),
            is_tutor: member.is_tutor,
            general_clearance_id: member.general_clearance_id.as_deref(),
            pole_clearances: &member.pole_clearances,
            ical_token_version: member.ical_token_version,
            suspended_at: member.suspended_at.map(IsoDate),
            suspended_reason: member.suspended_reason.as_deref(),
            suspended_by_id: member.suspended_by_id.as_deref(),
            created_at: IsoDate(member.created_at),
            updated_at: IsoDate(member.updated_at),
        }
    }
}

pub fn staff_member(member: &staff_member::Model) -> Value {
    json!(StaffMember::from(member))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceSession<'a> {
    id: &'a str,
    guild_id: &'a str,
    staff_user_id: &'a str,
    channel_id: &'a str,
    channel_name: Option<&'a str>,
    joined_at: IsoDate,
    left_at: Option<IsoDate>,
    duration_seconds: Option<i32>,
}

impl<'a> From<&'a voice_session::Model> for VoiceSession<'a> {
    fn from(session: &'a voice_session::Model) -> Self {
        Self {
            id: &session.id,
            guild_id: &session.guild_id,
            staff_user_id: &session.staff_user_id,
            channel_id: &session.channel_id,
            channel_name: session.channel_name.as_deref(),
            joined_at: IsoDate(session.joined_at),
            left_at: session.left_at.map(IsoDate),
            duration_seconds: session.duration_seconds,
        }
    }
}

pub fn voice_session(session: &voice_session::Model) -> Value {
    json!(VoiceSession::from(session))
}
