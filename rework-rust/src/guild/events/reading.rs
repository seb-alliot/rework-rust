//! `GET /events` and `GET /events/{event_id}`: the events of a server, then
//! one of them with its questions, its challenges, its players and those who
//! signed up.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t};

use super::{EVENTS, EventInPath};
use crate::{
    common::{
        format::{iso_date, merged},
        response::Failure,
    },
    entities::{
        custom_event_registration as registration, custom_form as form, event,
        event_ctf_challenge as challenge, event_participant as participant,
        event_quiz_question as question, member_profile as profile,
    },
    guild::{access::InGuild, features::sections::Sections, network::data_server},
};

/// `GET /events`: the latest first, each with what it counts.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    Sections::of(db, &member, EVENTS).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let events = event::Entity::find()
        .filter(event::Column::GuildId.eq(data_id))
        .order_by_desc(event::Column::CreatedAt)
        .all(db)
        .await?;
    if events.is_empty() {
        return Ok(Json(json!({ "events": [] })).into_response());
    }
    let ids = || events.iter().map(|event| event.id.as_str());
    let (questions, challenges, participants, registrations) = tokio::try_join!(
        question::Entity::find()
            .select_only()
            .column(question::Column::EventId)
            .column_as(question::Column::Id.count(), "count")
            .filter(question::Column::EventId.is_in(ids()))
            .group_by(question::Column::EventId)
            .into_tuple::<(String, i64)>()
            .all(db),
        challenge::Entity::find()
            .select_only()
            .column(challenge::Column::EventId)
            .column_as(challenge::Column::Id.count(), "count")
            .filter(challenge::Column::EventId.is_in(ids()))
            .group_by(challenge::Column::EventId)
            .into_tuple::<(String, i64)>()
            .all(db),
        participant::Entity::find()
            .select_only()
            .column(participant::Column::EventId)
            .column_as(participant::Column::Id.count(), "count")
            .filter(participant::Column::EventId.is_in(ids()))
            .group_by(participant::Column::EventId)
            .into_tuple::<(String, i64)>()
            .all(db),
        registration::Entity::find()
            .select_only()
            .column(registration::Column::EventId)
            .column_as(registration::Column::Id.count(), "count")
            .filter(registration::Column::EventId.is_in(ids()))
            .group_by(registration::Column::EventId)
            .into_tuple::<(String, i64)>()
            .all(db),
    )?;
    let counted = |counts: &[(String, i64)], event: &event::Model| {
        counts
            .iter()
            .find(|(event_id, _)| *event_id == event.id)
            .map_or(0, |(_, count)| *count)
    };

    let events: Vec<Value> = events
        .iter()
        .map(|event| {
            let mut shown = shown_event(event);
            shown["_count"] = json!({
                "questions": counted(&questions, event),
                "ctfChallenges": counted(&challenges, event),
                "participants": counted(&participants, event),
                "registrations": counted(&registrations, event),
            });
            shown
        })
        .collect();
    Ok(Json(json!({ "events": events })).into_response())
}

/// `GET /events/{event_id}`: the players by score, the earliest to reach it
/// first.
pub async fn read_one(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(EventInPath { event_id }): Path<EventInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    Sections::of(db, &member, EVENTS).await?;
    let data_id = data_server(db, &member.guild_id).await;
    // An event of another server opens nothing: an identifier alone isn't enough.
    let event = event::Entity::find_by_id(event_id.as_str())
        .filter(event::Column::GuildId.eq(data_id))
        .one(db)
        .await?;
    let Some(event) = event else {
        let why = t("api.event_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };

    let (questions, challenges, participants, registrations) = tokio::try_join!(
        question::Entity::find()
            .filter(question::Column::EventId.eq(event_id.as_str()))
            .order_by_asc(question::Column::SortOrder)
            .all(db),
        challenge::Entity::find()
            .filter(challenge::Column::EventId.eq(event_id.as_str()))
            .order_by_asc(challenge::Column::SortOrder)
            .all(db),
        participant::Entity::find()
            .filter(participant::Column::EventId.eq(event_id.as_str()))
            .order_by_desc(participant::Column::Score)
            .order_by_asc(participant::Column::LastSolveAt)
            .all(db),
        registration::Entity::find()
            .filter(registration::Column::EventId.eq(event_id.as_str()))
            .order_by_asc(registration::Column::CreatedAt)
            .all(db),
    )?;
    let form = match event.form_id.as_deref() {
        Some(form_id) => form::Entity::find_by_id(form_id).one(db).await?,
        None => None,
    };
    let profiles = if participants.is_empty() {
        Vec::new()
    } else {
        let servers: HashSet<&str> = participants
            .iter()
            .map(|player| player.guild_id.as_str())
            .collect();
        profile::Entity::find()
            .filter(profile::Column::GuildId.is_in(servers))
            .filter(
                profile::Column::UserId
                    .is_in(participants.iter().map(|player| player.user_id.as_str())),
            )
            .all(db)
            .await?
    };
    let profile_of = |player: &participant::Model| {
        profiles.iter().find(|profile| {
            profile.guild_id == player.guild_id && profile.user_id == player.user_id
        })
    };

    let participants: Vec<Value> = participants
        .iter()
        .map(|player| {
            let mut shown = shown_participant(player);
            shown["profile"] = profile_of(player).map(shown_profile).into();
            shown
        })
        .collect();
    let mut shown = shown_event(&event);
    shown["questions"] = questions
        .iter()
        .map(shown_question)
        .collect::<Vec<Value>>()
        .into();
    shown["ctfChallenges"] = challenges
        .iter()
        .map(shown_challenge)
        .collect::<Vec<Value>>()
        .into();
    shown["participants"] = participants.into();
    shown["registrations"] = registrations
        .iter()
        .map(shown_registration)
        .collect::<Vec<Value>>()
        .into();
    shown["customForm"] = form.as_ref().map(shown_form).into();
    Ok(Json(json!({ "event": shown })).into_response())
}

fn shown_event(event: &event::Model) -> Value {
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

fn shown_question(question: &question::Model) -> Value {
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

fn shown_challenge(challenge: &challenge::Model) -> Value {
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

fn shown_participant(participant: &participant::Model) -> Value {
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

fn shown_profile(profile: &profile::Model) -> Value {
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

fn shown_registration(registration: &registration::Model) -> Value {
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

fn shown_form(form: &form::Model) -> Value {
    json!({
        "id": form.id,
        "guildId": form.guild_id,
        "name": form.name,
        "description": form.description,
        "isActive": form.is_active,
        "isRecruitment": form.is_recruitment,
        "requiresDiscordAuth": form.requires_discord_auth,
        "maxSubmissionsPerUser": form.max_submissions_per_user,
        "closesAt": form.closes_at.as_ref().map(iso_date),
        "maxSubmissions": form.max_submissions,
        "structure": form.structure,
        "theme": form.theme,
        "customCss": form.custom_css,
        "hierarchyId": form.hierarchy_id,
        "recruitmentFlow": form.recruitment_flow,
        "maxPendingCandidatures": form.max_pending_candidatures,
        "maxAcceptedCandidatures": form.max_accepted_candidatures,
        "acceptedCapMode": form.accepted_cap_mode,
        "acceptedCount": form.accepted_count,
        "autoClosedReason": form.auto_closed_reason,
        "createdAt": iso_date(&form.created_at),
        "updatedAt": iso_date(&form.updated_at),
    })
}
