//! The parts of an event as they are shown.
use runique::prelude::serde_json::{Value, json};

use base::common::writing::format::{iso_date, merged};
use entities_community_life::{
    custom_event_registration as registration, event, event_ctf_challenge as challenge,
    event_participant as participant, event_quiz_question as question,
};
use entities_servers::member_profile as profile;

pub(super) fn shown_event(event: &event::Model) -> Value {
    json!({
        "id": event.id,
        "guildId": event.guild_id,
        "title": event.title,
        "description": event.description,
        "type": event.kind.db_value(),
        "status": event.status.db_value(),
        "channelId": event.channel_id,
        "messageId": event.message_id,
        "discordEventId": event.discord_event_id,
        "announcementChannelId": event.announcement_channel_id,
        "announcementMessageId": event.announcement_message_id,
        "formId": event.form_id,
        "triggerType": event.trigger_type,
        "triggerValue": event.trigger_value,
        "triggerStatus": event.trigger_status,
        "reminderSentAt": event.reminder_sent_at.as_ref().map(iso_date),
        "config": event.config,
        "createdAt": iso_date(&event.created_at),
        "updatedAt": iso_date(&event.updated_at),
    })
}

pub(super) fn shown_question(question: &question::Model) -> Value {
    json!({
        "id": question.id,
        "eventId": question.event_id,
        "text": question.text,
        "imageUrl": question.image_url,
        "options": question.options,
        "correctOptionIndex": question.correct_option_index,
        "sortOrder": question.sort_order,
        "status": question.status.db_value(),
        "startTime": question.start_time.as_ref().map(iso_date),
        "endTime": question.end_time.as_ref().map(iso_date),
    })
}

pub(super) fn shown_challenge(challenge: &challenge::Model) -> Value {
    json!({
        "id": challenge.id,
        "eventId": challenge.event_id,
        "title": challenge.title,
        "description": challenge.description,
        "flag": challenge.flag,
        "points": challenge.points,
        "roleIdReward": challenge.role_id_reward,
        "xpReward": challenge.xp_reward,
        "imageUrl": challenge.image_url,
        "sortOrder": challenge.sort_order,
        "createdAt": iso_date(&challenge.created_at),
        "updatedAt": iso_date(&challenge.updated_at),
    })
}

pub(super) fn shown_participant(participant: &participant::Model) -> Value {
    json!({
        "id": participant.id,
        "eventId": participant.event_id,
        "userId": participant.user_id,
        "guildId": participant.guild_id,
        "userTag": participant.user_tag,
        "username": participant.username,
        "score": participant.score,
        "lastSolveAt": participant.last_solve_at.as_ref().map(iso_date),
        "metadata": participant.metadata,
        "createdAt": iso_date(&participant.created_at),
    })
}

pub(super) fn shown_profile(profile: &profile::Model) -> Value {
    merged([
        json!({
            "id": profile.id,
            "guildId": profile.guild_id,
            "userId": profile.user_id,
            "userTag": profile.user_tag,
            "username": profile.username,
            "globalName": profile.global_name,
            "displayName": profile.display_name,
            "avatarUrl": profile.avatar_url,
            "bannerUrl": profile.banner_url,
            "accentColor": profile.accent_color,
            "locale": profile.locale,
            "isBot": profile.is_bot,
            "bio": profile.bio,
            "isProfilePrivate": profile.is_profile_private,
            "accountCreatedAt": profile.account_created_at.as_ref().map(iso_date),
            "guildJoinedAt": profile.guild_joined_at.as_ref().map(iso_date),
            "guildLeftAt": profile.guild_left_at.as_ref().map(iso_date),
            "firstSeenAt": iso_date(&profile.first_seen_at),
            "lastSeenAt": iso_date(&profile.last_seen_at),
            "onboardingCompletedAt": profile.onboarding_completed_at.as_ref().map(iso_date),
            "lastMessageAt": profile.last_message_at.as_ref().map(iso_date),
            "lastMessageChannelId": profile.last_message_channel_id,
            "messageCount": profile.message_count,
            "voiceSessionCount": profile.voice_session_count,
            "voiceTimeSeconds": profile.voice_time_seconds,
        }),
        json!({
            "voiceLastChannelId": profile.voice_last_channel_id,
            "voiceLastJoinedAt": profile.voice_last_joined_at.as_ref().map(iso_date),
            "voiceLastLeftAt": profile.voice_last_left_at.as_ref().map(iso_date),
            "lastReactionAt": profile.last_reaction_at.as_ref().map(iso_date),
            "lastDashboardLoginAt": profile.last_dashboard_login_at.as_ref().map(iso_date),
            "interactionCount": profile.interaction_count,
            "ghostStatus": profile.ghost_status,
            "ghostComputedAt": profile.ghost_computed_at.as_ref().map(iso_date),
            "rolesSnapshot": profile.roles_snapshot.as_deref().unwrap_or_default(),
            "primaryGuildId": profile.primary_guild_id,
            "primaryGuildTag": profile.primary_guild_tag,
            "primaryGuildBadge": profile.primary_guild_badge,
            "primaryGuildUpdatedAt": profile.primary_guild_updated_at.as_ref().map(iso_date),
            "boostingSince": profile.boosting_since.as_ref().map(iso_date),
            "isSuspectedDC": profile.is_suspected_dc,
            "dcScore": profile.dc_score,
            "lastDcAlertAt": profile.last_dc_alert_at.as_ref().map(iso_date),
            "moderatorNote": profile.moderator_note,
            "presenceTrackingOptOut": profile.presence_tracking_opt_out,
            "presenceOptOutAt": profile.presence_opt_out_at.as_ref().map(iso_date),
            "bumpReminderPingOptOut": profile.bump_reminder_ping_opt_out,
            "tempVoiceWriteNoAsk": profile.temp_voice_write_no_ask,
            "tempVoiceSavedSettings": profile.temp_voice_saved_settings,
            "createdAt": iso_date(&profile.created_at),
            "updatedAt": iso_date(&profile.updated_at),
        }),
    ])
}

pub(super) fn shown_registration(registration: &registration::Model) -> Value {
    json!({
        "id": registration.id,
        "eventId": registration.event_id,
        "guildId": registration.guild_id,
        "userId": registration.user_id,
        "username": registration.username,
        "userTag": registration.user_tag,
        "formData": registration.form_data,
        "seed": registration.seed,
        "teamName": registration.team_name,
        "teamMemberIds": registration.team_member_ids.as_deref().unwrap_or_default(),
        "createdAt": iso_date(&registration.created_at),
    })
}
