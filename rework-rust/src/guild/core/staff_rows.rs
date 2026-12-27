//! The rows of the staff and of its planning as the dashboard reads them: every column,
//! under the name the database gives it.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};

use base_writing::format::iso_date;
use entities_settings::{
    dashboard_feature_config as settings, dashboard_feature_role_access as role_rule,
    dashboard_role_access as level_rule, notification_target as target,
};
use entities_team::{
    staff_absence as absence, staff_call as call, staff_call_invitee as invitee,
    staff_meeting as meeting, staff_meeting_presence as presence, staff_member, staff_task as task,
    staff_voice_session as voice_session,
};

fn date(date: Option<NaiveDateTime>) -> Option<String> {
    date.as_ref().map(iso_date)
}

pub fn absence(absence: &absence::Model) -> Value {
    json!({
        "id": absence.id,
        "guildId": absence.guild_id,
        "staffUserId": absence.staff_user_id,
        "startDate": iso_date(&absence.start_date),
        "endDate": date(absence.end_date),
        "reason": absence.reason,
        "type": absence.kind,
        "message": absence.message,
        "isIndefinite": absence.is_indefinite,
        "notifyOnMention": absence.notify_on_mention,
        "status": absence.status.db_value(),
        "isVoid": absence.is_void,
        "superiorUserId": absence.superior_user_id,
        "superiorNotifiedAt": date(absence.superior_notified_at),
        "decisionByUserId": absence.decision_by_user_id,
        "decisionNote": absence.decision_note,
        "decidedAt": date(absence.decided_at),
        "endedByUserId": absence.ended_by_user_id,
        "endedAt": date(absence.ended_at),
        "createdAt": iso_date(&absence.created_at),
        "updatedAt": iso_date(&absence.updated_at),
    })
}

pub fn staff_member(member: &staff_member::Model) -> Value {
    json!({
        "id": member.id,
        "guildId": member.guild_id,
        "userId": member.user_id,
        "grade": member.grade,
        "joinedStaffAt": iso_date(&member.joined_staff_at),
        "currentRoleStartedAt": iso_date(&member.current_role_started_at),
        "userTag": member.user_tag,
        "username": member.username,
        "displayName": member.display_name,
        "avatarUrl": member.avatar_url,
        "isTutor": member.is_tutor,
        "generalClearanceId": member.general_clearance_id,
        "poleClearances": member.pole_clearances,
        "icalTokenVersion": member.ical_token_version,
        "suspendedAt": date(member.suspended_at),
        "suspendedReason": member.suspended_reason,
        "suspendedById": member.suspended_by_id,
        "createdAt": iso_date(&member.created_at),
        "updatedAt": iso_date(&member.updated_at),
    })
}

pub fn voice_session(session: &voice_session::Model) -> Value {
    json!({
        "id": session.id,
        "guildId": session.guild_id,
        "staffUserId": session.staff_user_id,
        "channelId": session.channel_id,
        "channelName": session.channel_name,
        "joinedAt": iso_date(&session.joined_at),
        "leftAt": date(session.left_at),
        "durationSeconds": session.duration_seconds,
    })
}

pub fn meeting(meeting: &meeting::Model) -> Value {
    json!({
        "id": meeting.id,
        "guildId": meeting.guild_id,
        "title": meeting.title,
        "description": meeting.description,
        "scheduledAt": iso_date(&meeting.scheduled_at),
        "endedAt": date(meeting.ended_at),
        "status": meeting.status.db_value(),
        "createdByUserId": meeting.created_by_user_id,
        "discordMessageId": meeting.discord_message_id,
        "discordEventId": meeting.discord_event_id,
        "voiceChannelId": meeting.voice_channel_id,
        "notificationSentAt": date(meeting.notification_sent_at),
        "notificationEndSentAt": date(meeting.notification_end_sent_at),
        "timezone": meeting.timezone,
        "createdAt": iso_date(&meeting.created_at),
        "updatedAt": iso_date(&meeting.updated_at),
    })
}

pub fn presence(presence: &presence::Model) -> Value {
    json!({
        "id": presence.id,
        "meetingId": presence.meeting_id,
        "staffUserId": presence.staff_user_id,
        "status": presence.status.db_value(),
        "checkInAt": date(presence.check_in_at),
        "note": presence.note,
        "createdAt": iso_date(&presence.created_at),
        "updatedAt": iso_date(&presence.updated_at),
    })
}

pub fn call(call: &call::Model) -> Value {
    json!({
        "id": call.id,
        "guildId": call.guild_id,
        "title": call.title,
        "description": call.description,
        "scheduledAt": iso_date(&call.scheduled_at),
        "endedAt": date(call.ended_at),
        "status": call.status.db_value(),
        "creatorId": call.creator_id,
        "channelMode": call.channel_mode,
        "channelType": call.channel_type,
        "discordChannelId": call.discord_channel_id,
        "isTempChannel": call.is_temp_channel,
        "createdAt": iso_date(&call.created_at),
        "updatedAt": iso_date(&call.updated_at),
    })
}

pub fn invitee(invitee: &invitee::Model) -> Value {
    json!({
        "id": invitee.id,
        "callId": invitee.call_id,
        "staffUserId": invitee.staff_user_id,
        "joinedAt": date(invitee.joined_at),
    })
}

pub fn task(task: &task::Model) -> Value {
    json!({
        "id": task.id,
        "guildId": task.guild_id,
        "title": task.title,
        "description": task.description,
        "status": task.status.db_value(),
        "priority": task.priority.db_value(),
        "dueDate": date(task.due_date),
        "durationMinutes": task.duration_minutes,
        "assigneeId": task.assignee_id,
        "creatorId": task.creator_id,
        "createdAt": iso_date(&task.created_at),
        "updatedAt": iso_date(&task.updated_at),
    })
}

pub fn settings(settings: &settings::Model) -> Value {
    json!({
        "id": settings.id,
        "guildId": settings.guild_id,
        "featureKey": settings.feature_key,
        "featureName": settings.feature_name,
        "enabled": settings.enabled,
        "channelId": settings.channel_id,
        "secondaryChannelId": settings.secondary_channel_id,
        "requiredRoleId": settings.required_role_id,
        "notificationRoleId": settings.notification_role_id,
        "notifyViaDiscordChannel": settings.notify_via_discord_channel,
        "notifyViaDM": settings.notify_via_dm,
        "notifyOnlyStaffRoles": settings.notify_only_staff_roles,
        "loggingEnabled": settings.logging_enabled,
        "userActivityTracking": settings.user_activity_tracking,
        "metadata": settings.metadata,
        "createdAt": iso_date(&settings.created_at),
        "updatedAt": iso_date(&settings.updated_at),
    })
}

pub fn level_rule(rule: &level_rule::Model) -> Value {
    json!({
        "id": rule.id,
        "guildId": rule.guild_id,
        "featureConfigId": rule.feature_id,
        "staffRoleLevel": rule.staff_role_level,
        "canView": rule.can_view,
        "canModerate": rule.can_moderate,
        "canConfigure": rule.can_configure,
        "canDelete": rule.can_delete,
        "metadata": rule.metadata,
        "createdAt": iso_date(&rule.created_at),
        "updatedAt": iso_date(&rule.updated_at),
    })
}

pub fn role_rule(rule: &role_rule::Model) -> Value {
    json!({
        "id": rule.id,
        "guildId": rule.guild_id,
        "featureConfigId": rule.feature_id,
        "roleId": rule.role_id,
        "canView": rule.can_view,
        "canModerate": rule.can_moderate,
        "canConfigure": rule.can_configure,
        "canDelete": rule.can_delete,
        "metadata": rule.metadata,
        "createdAt": iso_date(&rule.created_at),
        "updatedAt": iso_date(&rule.updated_at),
    })
}

pub fn notification_target(target: &target::Model) -> Value {
    json!({
        "id": target.id,
        "guildId": target.guild_id,
        "featureConfigId": target.feature_id,
        "targetType": target.target_type.db_value(),
        "targetId": target.target_id,
        "enabled": target.enabled,
        "createdAt": iso_date(&target.created_at),
        "updatedAt": iso_date(&target.updated_at),
    })
}

/// The members of the staff `ids` name, by their identifier.
pub async fn staff_by_id<'a>(
    db: &ADb,
    ids: impl Iterator<Item = &'a str>,
) -> Result<HashMap<String, staff_member::Model>, DbErr> {
    let ids: HashSet<&str> = ids.collect();
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let members = staff_member::Entity::find()
        .filter(staff_member::Column::Id.is_in(ids))
        .all(db)
        .await?;
    Ok(members
        .into_iter()
        .map(|member| (member.id.clone(), member))
        .collect())
}
