//! `GET /api/dashboard/guilds/{guild_id}/channels-management`: what the
//! channels page sets up in one answer. Threads opened by themselves, the
//! counters, the temporary voice channels and the honeypot.
//!
//! Saving them stays with the bot, which changes channels on Discord.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;
use runique::sea_orm::DerivePartialModel;
use runique::translation::t;

use super::temp_voice_policy::{Generator, Policy, more_generators, policy};
use crate::threads::auto_threads::{Doing, enter};
use base_web::response::Failure;
use entities_channels::{
    temp_voice_access_request_config as access_requests,
    temp_voice_mod_permissions_config as staff_rights,
};
use entities_servers::guild::{self, SanctionType};
use guild_core::access::Own;

/// The bot reads a shorter wait as one minute.
const SHORTEST_WAIT_AFTER_REFUSAL: i32 = 1;

/// What the page sets up, out of all the settings of the server.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "guild::Entity")]
struct ChannelSettings {
    temp_voice_channel_id: Option<String>,
    temp_voice_defaults: Option<Value>,
    temp_voice_generators: Option<Value>,
    auto_thread_enabled: bool,
    auto_thread_channels: Option<Vec<String>>,
    auto_thread_bots_enabled: bool,
    stats_enabled: bool,
    stats_config: Option<Value>,
    temp_voice_enabled: bool,
    temp_voice_category_id: Option<String>,
    temp_voice_name_template: String,
    temp_voice_required_role_id: Option<String>,
    honeypot_enabled: bool,
    honeypot_channel_id: Option<String>,
    honeypot_sanction: SanctionType,
    honeypot_reinvite: bool,
    honeypot_grace_seconds: i32,
    honeypot_duration_min: Option<i32>,
    honeypot_show_count: bool,
    honeypot_catch_count: i32,
    honeypot_notice_title: Option<String>,
    honeypot_notice_desc: Option<String>,
    word_stats_enabled: bool,
}

/// `saved` when it is one of `taken`, `usual` otherwise: these columns are
/// plain text, the database takes anything.
fn known_or_usual<'a>(taken: &[&str], saved: &'a str, usual: &'a str) -> &'a str {
    if taken.contains(&saved) { saved } else { usual }
}

/// Asking to enter a locked channel. A server that never set it up reads the
/// values the database would give it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ShownAccessRequests<'a> {
    enabled: bool,
    responders: &'a str,
    notify_via: &'a str,
    notify_channel_id: Option<&'a str>,
    request_expires_minutes: i32,
    deny_cooldown_minutes: i32,
}

impl<'a> ShownAccessRequests<'a> {
    fn of(saved: Option<&'a access_requests::Model>) -> Self {
        let Some(saved) = saved else {
            return Self {
                enabled: false,
                responders: "OWNER_AND_STAFF",
                notify_via: "VOICE",
                notify_channel_id: None,
                request_expires_minutes: 10,
                deny_cooldown_minutes: 10,
            };
        };
        Self {
            enabled: saved.enabled,
            responders: known_or_usual(
                &["OWNER", "OWNER_AND_STAFF"],
                &saved.responders,
                "OWNER_AND_STAFF",
            ),
            notify_via: known_or_usual(&["VOICE", "DM", "CHANNEL"], &saved.notify_via, "VOICE"),
            notify_channel_id: saved.notify_channel_id.as_deref(),
            request_expires_minutes: saved.request_expires_minutes,
            deny_cooldown_minutes: saved.deny_cooldown_minutes.max(SHORTEST_WAIT_AFTER_REFUSAL),
        }
    }
}

/// What owners may do from the panel of their channel, and how it looks. A
/// server that never set it up reads the values the database would give it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ShownStaffRights<'a> {
    can_rename: bool,
    can_change_limit: bool,
    can_lock: bool,
    can_change_write_mode: bool,
    can_kick_or_ban: bool,
    can_reserve: bool,
    can_transfer: bool,
    panel_compact_mode: bool,
    reservable_role_ids: &'a [String],
    reservation_overflow: &'a str,
    reservation_fallback_channel_id: Option<&'a str>,
    panel_mode: &'a str,
    state_layout: &'a str,
    state_colors: &'a str,
    panel_components: &'a str,
    reservation_fallback_mode: &'a str,
    per_generator_presentation: bool,
    owner_mention_placement: &'a str,
    handover_dm_enabled: bool,
    handover_delay_seconds: i32,
    claim_embed_enabled: bool,
    claim_who: &'a str,
    moderator_claim_override: bool,
    delete_when_empty: bool,
}

impl<'a> ShownStaffRights<'a> {
    fn of(saved: Option<&'a staff_rights::Model>) -> Self {
        let Some(saved) = saved else {
            return Self {
                can_rename: true,
                can_change_limit: true,
                can_lock: true,
                can_change_write_mode: true,
                can_kick_or_ban: true,
                can_reserve: true,
                can_transfer: true,
                panel_compact_mode: false,
                reservable_role_ids: &[],
                reservation_overflow: "ASK",
                reservation_fallback_channel_id: None,
                panel_mode: "CLASSIC",
                state_layout: "GRID3",
                state_colors: "NEUTRAL",
                panel_components: "V2",
                reservation_fallback_mode: "ANY_ROLE",
                per_generator_presentation: false,
                owner_mention_placement: "panel",
                handover_dm_enabled: true,
                handover_delay_seconds: 30,
                claim_embed_enabled: true,
                claim_who: "present",
                moderator_claim_override: true,
                delete_when_empty: true,
            };
        };
        Self {
            can_rename: saved.can_rename,
            can_change_limit: saved.can_change_limit,
            can_lock: saved.can_lock,
            can_change_write_mode: saved.can_change_write_mode,
            can_kick_or_ban: saved.can_kick_or_ban,
            can_reserve: saved.can_reserve,
            can_transfer: saved.can_transfer,
            panel_compact_mode: saved.panel_compact_mode,
            reservable_role_ids: saved.reservable_role_ids.as_deref().unwrap_or_default(),
            reservation_overflow: known_or_usual(
                &["ASK", "NOTHING", "MOVE", "DISCONNECT"],
                &saved.reservation_overflow,
                "ASK",
            ),
            reservation_fallback_channel_id: saved.reservation_fallback_channel_id.as_deref(),
            panel_mode: known_or_usual(&["CLASSIC", "FLAT"], &saved.panel_mode, "CLASSIC"),
            state_layout: known_or_usual(
                &["GRID3", "GRID2", "TABLE", "CARDS"],
                &saved.state_layout,
                "GRID3",
            ),
            state_colors: known_or_usual(
                &["NEUTRAL", "DARK", "LIGHT"],
                &saved.state_colors,
                "NEUTRAL",
            ),
            panel_components: known_or_usual(&["V1", "V2"], &saved.panel_components, "V2"),
            reservation_fallback_mode: known_or_usual(
                &["MEMBERS", "ANY_ROLE", "FORBIDDEN"],
                &saved.reservation_fallback_mode,
                "ANY_ROLE",
            ),
            per_generator_presentation: saved.per_generator_presentation,
            owner_mention_placement: known_or_usual(
                &["panel", "message", "none"],
                &saved.owner_mention_placement,
                "panel",
            ),
            handover_dm_enabled: saved.handover_dm_enabled,
            handover_delay_seconds: saved.handover_delay_seconds,
            claim_embed_enabled: saved.claim_embed_enabled,
            claim_who: known_or_usual(&["present", "moderators"], &saved.claim_who, "present"),
            moderator_claim_override: saved.moderator_claim_override,
            delete_when_empty: saved.delete_when_empty,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ChannelSettingsAnswer<'a> {
    auto_thread_enabled: bool,
    auto_thread_channels: &'a [String],
    auto_thread_bots_enabled: bool,
    stats_enabled: bool,
    stats_config: Option<&'a Value>,
    temp_voice_enabled: bool,
    temp_voice_channel_id: Option<&'a str>,
    temp_voice_category_id: Option<&'a str>,
    temp_voice_name_template: &'a str,
    temp_voice_required_role_id: Option<&'a str>,
    temp_voice_defaults: Policy<'a>,
    temp_voice_generators: Vec<Generator<'a>>,
    honeypot_enabled: bool,
    honeypot_channel_id: Option<&'a str>,
    honeypot_sanction: &'static str,
    honeypot_reinvite: bool,
    honeypot_grace_seconds: i32,
    honeypot_duration_min: Option<i32>,
    honeypot_show_count: bool,
    honeypot_catch_count: i32,
    honeypot_notice_title: Option<&'a str>,
    honeypot_notice_desc: Option<&'a str>,
    word_stats_enabled: bool,
    temp_voice_access_request: ShownAccessRequests<'a>,
    temp_voice_mod_permissions: ShownStaffRights<'a>,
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
    let (server, access_requests, staff_rights) = tokio::try_join!(
        guild::Entity::find_by_id(guild_id)
            .into_partial_model::<ChannelSettings>()
            .one(db),
        search!(access_requests::Entity => GuildId eq guild_id).first(db),
        search!(staff_rights::Entity => GuildId eq guild_id).first(db),
    )?;
    let Some(server) = server else {
        return Err(Failure::Refused(
            StatusCode::NOT_FOUND,
            json!({ "error": t("api.guild_not_found"), "code": "tv_guild_not_found" }),
        ));
    };

    // The page reads whole policies: it knows neither the usual values nor
    // what "never set up" means. `@everyone` has the server's identifier.
    let main_channel = server.temp_voice_channel_id.as_deref();
    Ok(Json(ChannelSettingsAnswer {
        auto_thread_enabled: server.auto_thread_enabled,
        auto_thread_channels: server.auto_thread_channels.as_deref().unwrap_or_default(),
        auto_thread_bots_enabled: server.auto_thread_bots_enabled,
        stats_enabled: server.stats_enabled,
        stats_config: server.stats_config.as_ref(),
        temp_voice_enabled: server.temp_voice_enabled,
        temp_voice_channel_id: main_channel,
        temp_voice_category_id: server.temp_voice_category_id.as_deref(),
        temp_voice_name_template: &server.temp_voice_name_template,
        temp_voice_required_role_id: server.temp_voice_required_role_id.as_deref(),
        temp_voice_defaults: policy(server.temp_voice_defaults.as_ref(), guild_id),
        temp_voice_generators: more_generators(
            server.temp_voice_generators.as_ref(),
            guild_id,
            main_channel,
        ),
        honeypot_enabled: server.honeypot_enabled,
        honeypot_channel_id: server.honeypot_channel_id.as_deref(),
        honeypot_sanction: server.honeypot_sanction.db_value(),
        honeypot_reinvite: server.honeypot_reinvite,
        honeypot_grace_seconds: server.honeypot_grace_seconds,
        honeypot_duration_min: server.honeypot_duration_min,
        honeypot_show_count: server.honeypot_show_count,
        honeypot_catch_count: server.honeypot_catch_count,
        honeypot_notice_title: server.honeypot_notice_title.as_deref(),
        honeypot_notice_desc: server.honeypot_notice_desc.as_deref(),
        word_stats_enabled: server.word_stats_enabled,
        temp_voice_access_request: ShownAccessRequests::of(access_requests.as_ref()),
        temp_voice_mod_permissions: ShownStaffRights::of(staff_rights.as_ref()),
    })
    .into_response())
}
