//! The parts of an event as they are shown.
use runique::prelude::{Serialize, serde_json::Value};

use base_writing::format::iso_date;
use entities_community_life::{
    custom_event_registration as registration, event, event_ctf_challenge as challenge,
    event_participant as participant, event_quiz_question as question,
};
use entities_servers::member_profile as profile;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ShownEvent<'a> {
    id: &'a str,
    guild_id: &'a str,
    title: &'a str,
    description: Option<&'a str>,
    #[serde(rename = "type")]
    kind: &'static str,
    status: &'static str,
    channel_id: Option<&'a str>,
    message_id: Option<&'a str>,
    discord_event_id: Option<&'a str>,
    announcement_channel_id: Option<&'a str>,
    announcement_message_id: Option<&'a str>,
    form_id: Option<&'a str>,
    trigger_type: Option<&'a str>,
    trigger_value: Option<&'a str>,
    trigger_status: &'a str,
    reminder_sent_at: Option<String>,
    config: Option<&'a Value>,
    created_at: String,
    updated_at: String,
}

pub(super) fn shown_event(event: &event::Model) -> ShownEvent<'_> {
    ShownEvent {
        id: &event.id,
        guild_id: &event.guild_id,
        title: &event.title,
        description: event.description.as_deref(),
        kind: event.kind.db_value(),
        status: event.status.db_value(),
        channel_id: event.channel_id.as_deref(),
        message_id: event.message_id.as_deref(),
        discord_event_id: event.discord_event_id.as_deref(),
        announcement_channel_id: event.announcement_channel_id.as_deref(),
        announcement_message_id: event.announcement_message_id.as_deref(),
        form_id: event.form_id.as_deref(),
        trigger_type: event.trigger_type.as_deref(),
        trigger_value: event.trigger_value.as_deref(),
        trigger_status: &event.trigger_status,
        reminder_sent_at: event.reminder_sent_at.as_ref().map(iso_date),
        config: event.config.as_ref(),
        created_at: iso_date(&event.created_at),
        updated_at: iso_date(&event.updated_at),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ShownQuestion<'a> {
    id: &'a str,
    event_id: &'a str,
    text: &'a str,
    image_url: Option<&'a str>,
    options: &'a Value,
    correct_option_index: i32,
    sort_order: i32,
    status: &'static str,
    start_time: Option<String>,
    end_time: Option<String>,
}

pub(super) fn shown_question(question: &question::Model) -> ShownQuestion<'_> {
    ShownQuestion {
        id: &question.id,
        event_id: &question.event_id,
        text: &question.text,
        image_url: question.image_url.as_deref(),
        options: &question.options,
        correct_option_index: question.correct_option_index,
        sort_order: question.sort_order,
        status: question.status.db_value(),
        start_time: question.start_time.as_ref().map(iso_date),
        end_time: question.end_time.as_ref().map(iso_date),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ShownChallenge<'a> {
    id: &'a str,
    event_id: &'a str,
    title: &'a str,
    description: &'a str,
    flag: &'a str,
    points: i32,
    role_id_reward: Option<&'a str>,
    xp_reward: i32,
    image_url: Option<&'a str>,
    sort_order: i32,
    created_at: String,
    updated_at: String,
}

pub(super) fn shown_challenge(challenge: &challenge::Model) -> ShownChallenge<'_> {
    ShownChallenge {
        id: &challenge.id,
        event_id: &challenge.event_id,
        title: &challenge.title,
        description: &challenge.description,
        flag: &challenge.flag,
        points: challenge.points,
        role_id_reward: challenge.role_id_reward.as_deref(),
        xp_reward: challenge.xp_reward,
        image_url: challenge.image_url.as_deref(),
        sort_order: challenge.sort_order,
        created_at: iso_date(&challenge.created_at),
        updated_at: iso_date(&challenge.updated_at),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ShownParticipant<'a> {
    id: &'a str,
    event_id: &'a str,
    user_id: &'a str,
    guild_id: &'a str,
    user_tag: Option<&'a str>,
    username: Option<&'a str>,
    score: i32,
    last_solve_at: Option<String>,
    metadata: Option<&'a Value>,
    created_at: String,
}

pub(super) fn shown_participant(participant: &participant::Model) -> ShownParticipant<'_> {
    ShownParticipant {
        id: &participant.id,
        event_id: &participant.event_id,
        user_id: &participant.user_id,
        guild_id: &participant.guild_id,
        user_tag: participant.user_tag.as_deref(),
        username: participant.username.as_deref(),
        score: participant.score,
        last_solve_at: participant.last_solve_at.as_ref().map(iso_date),
        metadata: participant.metadata.as_ref(),
        created_at: iso_date(&participant.created_at),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ShownProfile<'a> {
    id: &'a str,
    guild_id: &'a str,
    user_id: &'a str,
    user_tag: Option<&'a str>,
    username: Option<&'a str>,
    global_name: Option<&'a str>,
    display_name: Option<&'a str>,
    avatar_url: Option<&'a str>,
    banner_url: Option<&'a str>,
    accent_color: Option<i32>,
    locale: Option<&'a str>,
    is_bot: bool,
    bio: Option<&'a str>,
    is_profile_private: bool,
    account_created_at: Option<String>,
    guild_joined_at: Option<String>,
    guild_left_at: Option<String>,
    first_seen_at: String,
    last_seen_at: String,
    onboarding_completed_at: Option<String>,
    last_message_at: Option<String>,
    last_message_channel_id: Option<&'a str>,
    message_count: i32,
    voice_session_count: i32,
    voice_time_seconds: i32,
    voice_last_channel_id: Option<&'a str>,
    voice_last_joined_at: Option<String>,
    voice_last_left_at: Option<String>,
    last_reaction_at: Option<String>,
    last_dashboard_login_at: Option<String>,
    interaction_count: i32,
    ghost_status: Option<&'a str>,
    ghost_computed_at: Option<String>,
    roles_snapshot: &'a [String],
    primary_guild_id: Option<&'a str>,
    primary_guild_tag: Option<&'a str>,
    primary_guild_badge: Option<&'a str>,
    primary_guild_updated_at: Option<String>,
    boosting_since: Option<String>,
    #[serde(rename = "isSuspectedDC")]
    is_suspected_dc: bool,
    dc_score: Option<i32>,
    last_dc_alert_at: Option<String>,
    moderator_note: Option<&'a str>,
    presence_tracking_opt_out: bool,
    presence_opt_out_at: Option<String>,
    bump_reminder_ping_opt_out: bool,
    temp_voice_write_no_ask: Option<&'a Value>,
    temp_voice_saved_settings: Option<&'a Value>,
    created_at: String,
    updated_at: String,
}

pub(super) fn shown_profile(profile: &profile::Model) -> ShownProfile<'_> {
    ShownProfile {
        id: &profile.id,
        guild_id: &profile.guild_id,
        user_id: &profile.user_id,
        user_tag: profile.user_tag.as_deref(),
        username: profile.username.as_deref(),
        global_name: profile.global_name.as_deref(),
        display_name: profile.display_name.as_deref(),
        avatar_url: profile.avatar_url.as_deref(),
        banner_url: profile.banner_url.as_deref(),
        accent_color: profile.accent_color,
        locale: profile.locale.as_deref(),
        is_bot: profile.is_bot,
        bio: profile.bio.as_deref(),
        is_profile_private: profile.is_profile_private,
        account_created_at: profile.account_created_at.as_ref().map(iso_date),
        guild_joined_at: profile.guild_joined_at.as_ref().map(iso_date),
        guild_left_at: profile.guild_left_at.as_ref().map(iso_date),
        first_seen_at: iso_date(&profile.first_seen_at),
        last_seen_at: iso_date(&profile.last_seen_at),
        onboarding_completed_at: profile.onboarding_completed_at.as_ref().map(iso_date),
        last_message_at: profile.last_message_at.as_ref().map(iso_date),
        last_message_channel_id: profile.last_message_channel_id.as_deref(),
        message_count: profile.message_count,
        voice_session_count: profile.voice_session_count,
        voice_time_seconds: profile.voice_time_seconds,
        voice_last_channel_id: profile.voice_last_channel_id.as_deref(),
        voice_last_joined_at: profile.voice_last_joined_at.as_ref().map(iso_date),
        voice_last_left_at: profile.voice_last_left_at.as_ref().map(iso_date),
        last_reaction_at: profile.last_reaction_at.as_ref().map(iso_date),
        last_dashboard_login_at: profile.last_dashboard_login_at.as_ref().map(iso_date),
        interaction_count: profile.interaction_count,
        ghost_status: profile.ghost_status.as_deref(),
        ghost_computed_at: profile.ghost_computed_at.as_ref().map(iso_date),
        roles_snapshot: profile.roles_snapshot.as_deref().unwrap_or_default(),
        primary_guild_id: profile.primary_guild_id.as_deref(),
        primary_guild_tag: profile.primary_guild_tag.as_deref(),
        primary_guild_badge: profile.primary_guild_badge.as_deref(),
        primary_guild_updated_at: profile.primary_guild_updated_at.as_ref().map(iso_date),
        boosting_since: profile.boosting_since.as_ref().map(iso_date),
        is_suspected_dc: profile.is_suspected_dc,
        dc_score: profile.dc_score,
        last_dc_alert_at: profile.last_dc_alert_at.as_ref().map(iso_date),
        moderator_note: profile.moderator_note.as_deref(),
        presence_tracking_opt_out: profile.presence_tracking_opt_out,
        presence_opt_out_at: profile.presence_opt_out_at.as_ref().map(iso_date),
        bump_reminder_ping_opt_out: profile.bump_reminder_ping_opt_out,
        temp_voice_write_no_ask: profile.temp_voice_write_no_ask.as_ref(),
        temp_voice_saved_settings: profile.temp_voice_saved_settings.as_ref(),
        created_at: iso_date(&profile.created_at),
        updated_at: iso_date(&profile.updated_at),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ShownRegistration<'a> {
    id: &'a str,
    event_id: &'a str,
    guild_id: &'a str,
    user_id: &'a str,
    username: Option<&'a str>,
    user_tag: Option<&'a str>,
    form_data: Option<&'a Value>,
    seed: Option<i32>,
    team_name: Option<&'a str>,
    team_member_ids: &'a [String],
    created_at: String,
}

pub(super) fn shown_registration(registration: &registration::Model) -> ShownRegistration<'_> {
    ShownRegistration {
        id: &registration.id,
        event_id: &registration.event_id,
        guild_id: &registration.guild_id,
        user_id: &registration.user_id,
        username: registration.username.as_deref(),
        user_tag: registration.user_tag.as_deref(),
        form_data: registration.form_data.as_ref(),
        seed: registration.seed,
        team_name: registration.team_name.as_deref(),
        team_member_ids: registration.team_member_ids.as_deref().unwrap_or_default(),
        created_at: iso_date(&registration.created_at),
    }
}
