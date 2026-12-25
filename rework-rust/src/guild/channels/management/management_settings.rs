//! `GET /api/dashboard/guilds/{guild_id}/channels-management`: what the
//! channels page sets up in one answer. Threads opened by themselves, the
//! counters, the temporary voice channels and the honeypot.
//!
//! Saving them stays with the bot, which changes channels on Discord.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;
use runique::translation::t;

use super::temp_voice_policy::{more_generators, policy};
use crate::threads::auto_threads::{Doing, enter};
use base::common::{web::response::Failure, writing::format::merged};
use entities_channels::{
    temp_voice_access_request_config as access_requests,
    temp_voice_mod_permissions_config as staff_rights,
};
use entities_servers::guild;
use guild_core::access::Own;

/// The bot reads a shorter wait as one minute.
const SHORTEST_WAIT_AFTER_REFUSAL: i32 = 1;

/// `saved` when it is one of `taken`, `usual` otherwise: these columns are
/// plain text, the database takes anything.
fn known_or_usual<'a>(taken: &[&str], saved: &'a str, usual: &'a str) -> &'a str {
    if taken.contains(&saved) { saved } else { usual }
}

/// Asking to enter a locked channel. A server that never set it up reads the
/// values the database would give it.
fn shown_access_requests(saved: Option<&access_requests::Model>) -> Value {
    let Some(saved) = saved else {
        return json!({
            "enabled": false,
            "responders": "OWNER_AND_STAFF",
            "notifyVia": "VOICE",
            "notifyChannelId": null,
            "requestExpiresMinutes": 10,
            "denyCooldownMinutes": 10,
        });
    };
    json!({
        "enabled": saved.enabled,
        "responders": known_or_usual(&["OWNER", "OWNER_AND_STAFF"], &saved.responders, "OWNER_AND_STAFF"),
        "notifyVia": known_or_usual(&["VOICE", "DM", "CHANNEL"], &saved.notify_via, "VOICE"),
        "notifyChannelId": saved.notify_channel_id,
        "requestExpiresMinutes": saved.request_expires_minutes,
        "denyCooldownMinutes": saved.deny_cooldown_minutes.max(SHORTEST_WAIT_AFTER_REFUSAL),
    })
}

/// What owners may do from the panel of their channel, and how it looks. A
/// server that never set it up reads the values the database would give it.
fn shown_staff_rights(saved: Option<&staff_rights::Model>) -> Value {
    let Some(saved) = saved else {
        return merged([
            json!({
                "canRename": true,
                "canChangeLimit": true,
                "canLock": true,
                "canChangeWriteMode": true,
                "canKickOrBan": true,
                "canReserve": true,
                "canTransfer": true,
                "panelCompactMode": false,
                "reservableRoleIds": [],
                "reservationOverflow": "ASK",
                "reservationFallbackChannelId": null,
                "panelMode": "CLASSIC",
            }),
            json!({
                "stateLayout": "GRID3",
                "stateColors": "NEUTRAL",
                "panelComponents": "V2",
                "reservationFallbackMode": "ANY_ROLE",
                "perGeneratorPresentation": false,
                "ownerMentionPlacement": "panel",
                "handoverDmEnabled": true,
                "handoverDelaySeconds": 30,
                "claimEmbedEnabled": true,
                "claimWho": "present",
                "moderatorClaimOverride": true,
                "deleteWhenEmpty": true,
            }),
        ]);
    };
    merged([
        json!({
            "canRename": saved.can_rename,
            "canChangeLimit": saved.can_change_limit,
            "canLock": saved.can_lock,
            "canChangeWriteMode": saved.can_change_write_mode,
            "canKickOrBan": saved.can_kick_or_ban,
            "canReserve": saved.can_reserve,
            "canTransfer": saved.can_transfer,
            "panelCompactMode": saved.panel_compact_mode,
            "reservableRoleIds": saved.reservable_role_ids.as_deref().unwrap_or_default(),
            "reservationOverflow": known_or_usual(
                &["ASK", "NOTHING", "MOVE", "DISCONNECT"],
                &saved.reservation_overflow,
                "ASK",
            ),
            "reservationFallbackChannelId": saved.reservation_fallback_channel_id,
            "panelMode": known_or_usual(&["CLASSIC", "FLAT"], &saved.panel_mode, "CLASSIC"),
        }),
        json!({
            "stateLayout": known_or_usual(&["GRID3", "GRID2", "TABLE", "CARDS"], &saved.state_layout, "GRID3"),
            "stateColors": known_or_usual(&["NEUTRAL", "DARK", "LIGHT"], &saved.state_colors, "NEUTRAL"),
            "panelComponents": known_or_usual(&["V1", "V2"], &saved.panel_components, "V2"),
            "reservationFallbackMode": known_or_usual(
                &["MEMBERS", "ANY_ROLE", "FORBIDDEN"],
                &saved.reservation_fallback_mode,
                "ANY_ROLE",
            ),
            "perGeneratorPresentation": saved.per_generator_presentation,
            "ownerMentionPlacement": known_or_usual(
                &["panel", "message", "none"],
                &saved.owner_mention_placement,
                "panel",
            ),
            "handoverDmEnabled": saved.handover_dm_enabled,
            "handoverDelaySeconds": saved.handover_delay_seconds,
            "claimEmbedEnabled": saved.claim_embed_enabled,
            "claimWho": known_or_usual(&["present", "moderators"], &saved.claim_who, "present"),
            "moderatorClaimOverride": saved.moderator_claim_override,
            "deleteWhenEmpty": saved.delete_when_empty,
        }),
    ])
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;

    // All of it names channels and roles of this server: it stays its own in
    // a network.
    let guild_id = member.guild_id.as_str();
    let server = guild::Entity::find_by_id(guild_id).one(db).await?;
    let Some(server) = server else {
        return Err(Failure::Refused(
            StatusCode::NOT_FOUND,
            json!({ "error": t("api.guild_not_found"), "code": "tv_guild_not_found" }),
        ));
    };
    let access_requests = access_requests::Entity::find_by_id(guild_id)
        .one(db)
        .await?;
    let staff_rights = staff_rights::Entity::find_by_id(guild_id).one(db).await?;

    // The page reads whole policies: it knows neither the usual values nor
    // what "never set up" means. `@everyone` has the server's identifier.
    let main_channel = server.temp_voice_channel_id.as_deref();
    let defaults = policy(server.temp_voice_defaults.as_ref(), guild_id);
    let generators = more_generators(
        server.temp_voice_generators.as_ref(),
        guild_id,
        main_channel,
    );

    Ok(Json(merged([
        json!({
            "autoThreadEnabled": server.auto_thread_enabled,
            "autoThreadChannels": server.auto_thread_channels.as_deref().unwrap_or_default(),
            "autoThreadBotsEnabled": server.auto_thread_bots_enabled,
            "statsEnabled": server.stats_enabled,
            "statsConfig": server.stats_config,
            "tempVoiceEnabled": server.temp_voice_enabled,
            "tempVoiceChannelId": server.temp_voice_channel_id,
            "tempVoiceCategoryId": server.temp_voice_category_id,
            "tempVoiceNameTemplate": server.temp_voice_name_template,
            "tempVoiceRequiredRoleId": server.temp_voice_required_role_id,
            "tempVoiceDefaults": defaults,
            "tempVoiceGenerators": generators,
        }),
        json!({
            "honeypotEnabled": server.honeypot_enabled,
            "honeypotChannelId": server.honeypot_channel_id,
            "honeypotSanction": server.honeypot_sanction.db_value(),
            "honeypotReinvite": server.honeypot_reinvite,
            "honeypotGraceSeconds": server.honeypot_grace_seconds,
            "honeypotDurationMin": server.honeypot_duration_min,
            "honeypotShowCount": server.honeypot_show_count,
            "honeypotCatchCount": server.honeypot_catch_count,
            "wordStatsEnabled": server.word_stats_enabled,
            "tempVoiceAccessRequest": shown_access_requests(access_requests.as_ref()),
            "tempVoiceModPermissions": shown_staff_rights(staff_rights.as_ref()),
        }),
    ]))
    .into_response())
}
