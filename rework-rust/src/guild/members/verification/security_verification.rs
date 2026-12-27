//! `GET /api/dashboard/guilds/{guild_id}/verification`: how a newcomer proves
//! who they are, what warnings weigh and the cleaning of old bans.
//!
//! These are settings of the server itself, even inside a network. The route that
//! saves them stays with the bot. Its pages save them here (`change`), but when they
//! turn the word statistics on: the bot then goes through the messages it kept.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Map, Value};
use runique::{prelude::*, translation::t, utils::aliases::ADb};
use sea_orm::DerivePartialModel;

use base_cache::shared_with_bot::forget_server_at_once;
use base_database::db::{read_column, set_if_present};
use base_web::response::Failure;
use base_writing::sent_values::cut_text;
use entities_servers::guild::{self, VerificationAction, VerificationLevel, VerificationMode};
use guild_core::{
    access::InGuild,
    features::sections::{self, Sections},
    journal,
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
    let server = guild::Entity::find_by_id(member.guild_id.as_str())
        .into_partial_model::<Verification>()
        .one(db)
        .await?;
    let Some(server) = server else {
        let why = t("api.server_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    Ok(Json(verification_as_json(&server)).into_response())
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
    let is_on: Option<bool> = read_column::<guild::Entity, _>(
        db,
        guild::Column::WordStatsEnabled,
        (guild::Column::Id, member.guild_id.as_str()),
    )
    .await?;
    Ok(is_on == Some(false))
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
        set_if_present(word(name).map(|written| cut_text(written, longest).to_string()))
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
    guild_core::save(db, &member.guild_id, changes).await?;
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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownVerification<'a> {
    pub verification_enabled: bool,
    pub verification_mode: &'a str,
    pub verification_action: &'a str,
    pub verification_channel_id: Option<&'a str>,
    pub verification_fallback_channel_id: Option<&'a str>,
    pub verification_role_id: Option<&'a str>,
    pub verification_log_channel_id: Option<&'a str>,
    pub verification_embed_title: &'a str,
    pub verification_embed_desc: &'a str,
    pub verification_embed_color: &'a str,
    pub verification_on_join: bool,
    pub verification_save_ip: bool,
    pub verification_save_device: bool,
    pub verification_level_command: &'a str,
    pub verification_level_join: &'a str,
    pub verification_warn_threshold: Option<i32>,
    pub verification_warn_auto_mode: &'a str,
    pub verification_warn_reason: &'a str,
    pub warn_weighting_enabled: bool,
    pub warn_decay_days: Option<i32>,
    pub automod_warn_weight: i32,
    pub count_archived_in_warn_score: bool,
    pub warn_auto_archive_days: Option<i32>,
    pub word_stats_enabled: bool,
    pub ban_hygiene_enabled: bool,
}

/// The columns of the server the page shows.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "guild::Entity")]
struct Verification {
    verification_enabled: bool,
    verification_mode: VerificationMode,
    verification_action: VerificationAction,
    verification_channel_id: Option<String>,
    verification_fallback_channel_id: Option<String>,
    verification_role_id: Option<String>,
    verification_log_channel_id: Option<String>,
    verification_embed_title: String,
    verification_embed_desc: String,
    verification_embed_color: String,
    verification_on_join: bool,
    verification_save_ip: bool,
    verification_save_device: bool,
    verification_level_command: VerificationLevel,
    verification_level_join: VerificationLevel,
    verification_warn_threshold: Option<i32>,
    verification_warn_auto_mode: String,
    verification_warn_reason: String,
    warn_weighting_enabled: bool,
    warn_decay_days: Option<i32>,
    automod_warn_weight: i32,
    count_archived_in_warn_score: bool,
    warn_auto_archive_days: Option<i32>,
    word_stats_enabled: bool,
    ban_hygiene_enabled: bool,
}

fn verification_as_json(server: &Verification) -> ShownVerification<'_> {
    ShownVerification {
        verification_enabled: server.verification_enabled,
        verification_mode: server.verification_mode.db_value(),
        verification_action: server.verification_action.db_value(),
        verification_channel_id: server.verification_channel_id.as_deref(),
        verification_fallback_channel_id: server.verification_fallback_channel_id.as_deref(),
        verification_role_id: server.verification_role_id.as_deref(),
        verification_log_channel_id: server.verification_log_channel_id.as_deref(),
        verification_embed_title: &server.verification_embed_title,
        verification_embed_desc: &server.verification_embed_desc,
        verification_embed_color: &server.verification_embed_color,
        verification_on_join: server.verification_on_join,
        verification_save_ip: server.verification_save_ip,
        verification_save_device: server.verification_save_device,
        verification_level_command: server.verification_level_command.db_value(),
        verification_level_join: server.verification_level_join.db_value(),
        verification_warn_threshold: server.verification_warn_threshold,
        verification_warn_auto_mode: &server.verification_warn_auto_mode,
        verification_warn_reason: &server.verification_warn_reason,
        warn_weighting_enabled: server.warn_weighting_enabled,
        warn_decay_days: server.warn_decay_days,
        automod_warn_weight: server.automod_warn_weight,
        count_archived_in_warn_score: server.count_archived_in_warn_score,
        warn_auto_archive_days: server.warn_auto_archive_days,
        word_stats_enabled: server.word_stats_enabled,
        ban_hygiene_enabled: server.ban_hygiene_enabled,
    }
}
