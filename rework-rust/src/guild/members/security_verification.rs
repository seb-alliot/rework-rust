//! `GET /api/dashboard/guilds/{guild_id}/verification`: how a newcomer proves
//! who they are, what warnings weigh and the cleaning of old bans.
//!
//! These are settings of the server itself, even inside a network. Saving
//! them stays with the bot: it turns the word statistics on with them.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t};

use crate::{
    common::response::Failure,
    entities::guild,
    guild::{
        access::InGuild,
        features::sections::{self, Sections},
    },
};

/// The module the settings belong to.
const SECURITY_VERIFICATION: &str = "security_verification";
/// The section whose rules open them: the tab sits in the double accounts.
const DOUBLE_ACCOUNTS: &str = "double_accounts";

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
