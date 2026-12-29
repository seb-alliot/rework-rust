//! `GET /api/dashboard/guilds/{guild_id}/verification`: how a newcomer proves
//! who they are, what warnings weigh and the cleaning of old bans.
//!
//! These are settings of the server itself, even inside a network.
use runique::prelude::Serialize;
use runique::sea_orm::DerivePartialModel;
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use base_web::response::Failure;
use entities_servers::guild::{self, VerificationAction, VerificationLevel, VerificationMode};
use guild_core::{
    access::InGuild,
    features::sections::{self, Sections},
};

/// The module the settings belong to.
pub(super) const SECURITY_VERIFICATION: &str = "security_verification";
/// The section whose rules open them: the tab sits in the double accounts.
pub(super) const DOUBLE_ACCOUNTS: &str = "double_accounts";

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
