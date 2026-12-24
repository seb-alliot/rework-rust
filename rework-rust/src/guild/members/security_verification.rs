//! `GET /api/dashboard/guilds/{guild_id}/verification`: how a newcomer proves
//! who they are, what warnings weigh and the cleaning of old bans.
//!
//! These are settings of the server itself, even inside a network. The route that
//! saves them stays with the bot. Its pages save them here (`change`), but when they
//! turn the word statistics on: the bot then goes through the messages it kept.
use runique::prelude::serde_json::{Map, Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::{db::set_if_present, response::Failure, sent_values::cut},
    entities::guild,
    guild::{
        self as servers,
        access::InGuild,
        features::sections::{self, Sections},
        journal,
    },
};

/// The module the settings belong to.
const SECURITY_VERIFICATION: &str = "security_verification";
/// The section whose rules open them: the tab sits in the double accounts.
const DOUBLE_ACCOUNTS: &str = "double_accounts";

const LONGEST_TITLE: usize = 256;
const LONGEST_DESCRIPTION: usize = 2048;
const LONGEST_REASON: usize = 512;
/// What a warn given by a filter weighs at most.
const HEAVIEST_WARN: i64 = 3;

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let rights = Sections::of(db, &member, SECURITY_VERIFICATION)
        .await?
        .rights(DOUBLE_ACCOUNTS);
    if !member.access.can_manage_settings() && !rights.can_view {
        return Err(sections::closed(DOUBLE_ACCOUNTS));
    }
    let Some(server) = guild::Entity::find_by_id(member.guild_id.as_str())
        .one(db)
        .await?
    else {
        let why = t("api.server_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    Ok(Json(shown(&server)).into_response())
}

/// Whether the module of these settings runs: it is turned on and off with them.
pub async fn is_running(db: &ADb, member: &InGuild) -> Result<bool, Failure> {
    let sections = Sections::of_any_module(db, member).await?;
    Ok(!sections.is_off(SECURITY_VERIFICATION))
}

/// Whether saving `sent` turns the word statistics on, which only the bot does.
pub async fn starts_word_statistics(
    db: &ADb,
    member: &InGuild,
    sent: &Map<String, Value>,
) -> Result<bool, Failure> {
    if sent.get("wordStatsEnabled") != Some(&Value::Bool(true)) {
        return Ok(false);
    }
    let server = guild::Entity::find_by_id(member.guild_id.as_str())
        .one(db)
        .await?;
    Ok(server.is_some_and(|server| !server.word_stats_enabled))
}

/// Saves the settings `sent`, by the names of `shown`: what isn't there, or isn't one
/// of its values, stays as it is.
pub async fn change(
    engine: &AEngine,
    member: &InGuild,
    sent: &Map<String, Value>,
) -> Result<(), Failure> {
    let db = &engine.db;
    let rights = Sections::of(db, member, SECURITY_VERIFICATION)
        .await?
        .rights(DOUBLE_ACCOUNTS);
    if !member.access.can_manage_settings() && !rights.can_configure {
        return Err(sections::admins_only());
    }
    let switch = |name: &str| set_if_present(sent.get(name).and_then(Value::as_bool));
    let place = |name: &str| {
        let id = sent.get(name);
        set_if_present(id.map(|id| id.as_str().map(str::to_string)))
    };
    let word = |name: &str| sent.get(name).and_then(Value::as_str);
    let written = |name: &str, longest: usize| {
        set_if_present(word(name).map(|written| cut(written, longest).to_string()))
    };
    let changes = guild::ActiveModel {
        verification_enabled: switch("verificationEnabled"),
        verification_mode: set_if_present(
            word("verificationMode").and_then(|mode| mode.parse().ok()),
        ),
        verification_action: set_if_present(
            word("verificationAction").and_then(|action| action.parse().ok()),
        ),
        verification_level_command: set_if_present(
            word("verificationLevelCommand").and_then(|level| level.parse().ok()),
        ),
        verification_level_join: set_if_present(
            word("verificationLevelJoin").and_then(|level| level.parse().ok()),
        ),
        verification_channel_id: place("verificationChannelId"),
        verification_fallback_channel_id: place("verificationFallbackChannelId"),
        verification_role_id: place("verificationRoleId"),
        verification_log_channel_id: place("verificationLogChannelId"),
        verification_embed_title: written("verificationEmbedTitle", LONGEST_TITLE),
        verification_embed_desc: written("verificationEmbedDesc", LONGEST_DESCRIPTION),
        verification_embed_color: set_if_present(
            word("verificationEmbedColor").map(str::to_string),
        ),
        verification_on_join: switch("verificationOnJoin"),
        verification_save_ip: switch("verificationSaveIp"),
        verification_save_device: switch("verificationSaveDevice"),
        verification_warn_threshold: set_if_present(limit(sent, "verificationWarnThreshold")),
        verification_warn_auto_mode: set_if_present(
            word("verificationWarnAutoMode")
                .filter(|mode| matches!(*mode, "FULL_AUTO" | "NOTIFY_STAFF"))
                .map(str::to_string),
        ),
        verification_warn_reason: written("verificationWarnReason", LONGEST_REASON),
        warn_weighting_enabled: switch("warnWeightingEnabled"),
        warn_decay_days: set_if_present(limit(sent, "warnDecayDays")),
        automod_warn_weight: set_if_present(
            sent.get("automodWarnWeight")
                .and_then(Value::as_i64)
                .map(|weight| weight.clamp(0, HEAVIEST_WARN) as i32),
        ),
        count_archived_in_warn_score: switch("countArchivedInWarnScore"),
        warn_auto_archive_days: set_if_present(limit(sent, "warnAutoArchiveDays")),
        word_stats_enabled: switch("wordStatsEnabled"),
        ban_hygiene_enabled: switch("banHygieneEnabled"),
        ..<guild::ActiveModel as Default>::default()
    };
    servers::save(db, &member.guild_id, changes).await?;
    forget_server_at_once(engine, &member.guild_id).await;
    let entry = journal::Entry {
        module: "Vérification de sécurité",
        action: "Sauvegarde configuration Vérification",
        details: "Configuration de la vérification de sécurité mise à jour.",
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(db, member, entry).await;
    Ok(())
}

/// A number of days or of warns: 0 and `null` are none. `None` when it isn't one.
fn limit(sent: &Map<String, Value>, name: &str) -> Option<Option<i32>> {
    match sent.get(name)? {
        Value::Null => Some(None),
        number => match number.as_i64()? {
            0 => Some(None),
            number => i32::try_from(number)
                .ok()
                .filter(|number| *number > 0)
                .map(Some),
        },
    }
}

fn shown(server: &guild::Model) -> Value {
    json!({
        "verificationEnabled": server.verification_enabled,
        "verificationMode": server.verification_mode.db_value(),
        "verificationAction": server.verification_action.db_value(),
        "verificationChannelId": server.verification_channel_id,
        "verificationFallbackChannelId": server.verification_fallback_channel_id,
        "verificationRoleId": server.verification_role_id,
        "verificationLogChannelId": server.verification_log_channel_id,
        "verificationEmbedTitle": server.verification_embed_title,
        "verificationEmbedDesc": server.verification_embed_desc,
        "verificationEmbedColor": server.verification_embed_color,
        "verificationOnJoin": server.verification_on_join,
        "verificationSaveIp": server.verification_save_ip,
        "verificationSaveDevice": server.verification_save_device,
        "verificationLevelCommand": server.verification_level_command.db_value(),
        "verificationLevelJoin": server.verification_level_join.db_value(),
        "verificationWarnThreshold": server.verification_warn_threshold,
        "verificationWarnAutoMode": server.verification_warn_auto_mode,
        "verificationWarnReason": server.verification_warn_reason,
        "warnWeightingEnabled": server.warn_weighting_enabled,
        "warnDecayDays": server.warn_decay_days,
        "automodWarnWeight": server.automod_warn_weight,
        "countArchivedInWarnScore": server.count_archived_in_warn_score,
        "warnAutoArchiveDays": server.warn_auto_archive_days,
        "wordStatsEnabled": server.word_stats_enabled,
        "banHygieneEnabled": server.ban_hygiene_enabled,
    })
}
