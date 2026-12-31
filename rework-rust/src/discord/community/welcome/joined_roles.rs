//! The roles given on arrival: one to the members, others to the bots.
use runique::prelude::*;

use super::newcomer::Newcomer;
use base_database::db::read_column;
use base_discord::{
    DiscordError,
    members::roles,
    rights::{permissions::ADMINISTRATOR, reach::BotReach},
    server_content::server::{self, Server},
};
use discord_shared::language::said;
use entities_protection::{auto_mod_config as automod, raid_protection_config as raid};
use entities_servers::welcome_config::Model as Settings;
use guild_core::language::spoken_on;

/// The roles of the bots (Automod, anti-bot). Those of an integration, those the bot can't
/// reach and those of an administrator are left out: no bot gets such rights by itself.
pub async fn give_to_bot(newcomer: &Newcomer) {
    let (db, guild_id) = (&newcomer.engine.db, newcomer.guild_id.as_str());
    let chosen = read_column::<automod::Entity, Option<Vec<String>>>(
        db,
        automod::Column::AntiBotRoleIds,
        (automod::Column::GuildId, guild_id),
    )
    .await;
    let role_ids = match chosen {
        Ok(chosen) => chosen.flatten().unwrap_or_default(),
        Err(error) => {
            tracing::error!(%error, guild_id, "rôles des bots illisibles");
            return;
        }
    };
    if role_ids.is_empty() {
        return;
    }
    let user_id = newcomer.user_id();
    let reach = match BotReach::on(guild_id).await {
        Ok(reach) => reach,
        Err(error) => {
            tracing::error!(%error, guild_id, user_id, "rôles de bot non attribués");
            return;
        }
    };
    let reason = said(spoken_on(db, guild_id).await, "x6_welcome_reason_bot_roles");
    for role_id in &role_ids {
        if !is_harmless(newcomer.server(), role_id) || !reach.may_give(role_id) {
            tracing::warn!(
                guild_id,
                role_id,
                "rôle de bot hors de portée ou administrateur, ignoré"
            );
            continue;
        }
        if let Err(error) = roles::give(guild_id, user_id, role_id, &reason).await {
            tracing::error!(%error, guild_id, user_id, role_id, "rôle de bot non attribué");
        }
    }
}

/// The role of the newcomers. It is often the only one that opens the server: whatever
/// holds it back is told in the logs.
pub async fn give_to_member(newcomer: &Newcomer, settings: &Settings) {
    let chosen = settings.join_role_id.as_deref();
    let Some(role_id) = chosen.filter(|id| !id.is_empty()) else {
        return;
    };
    let (guild_id, user_id) = (newcomer.guild_id.as_str(), newcomer.user_id());
    match give_join_role(newcomer, role_id).await {
        Ok(None) => {}
        Ok(Some(why)) => tracing::warn!(guild_id, role_id, why, "auto-rôle ignoré"),
        Err(error) => {
            tracing::error!(%error, guild_id, user_id, role_id, "auto-rôle non attribué");
        }
    }
}

/// Why the role isn't given, when it can't be.
async fn give_join_role(
    newcomer: &Newcomer,
    role_id: &str,
) -> Result<Option<&'static str>, DiscordError> {
    let (db, guild_id) = (&newcomer.engine.db, newcomer.guild_id.as_str());
    // One just made isn't in what is kept of the server.
    let reach = BotReach::with_roles(guild_id, &[role_id]).await?;
    if !reach.knows(role_id) {
        return Ok(Some("rôle introuvable"));
    }
    let unverified = read_column::<raid::Entity, Option<String>>(
        db,
        raid::Column::CaptchaUnverifiedRoleId,
        (raid::Column::GuildId, guild_id),
    )
    .await;
    match unverified {
        // The captcha takes it back once passed: given here, it would hold the member.
        Ok(Some(Some(unverified))) if unverified == role_id => {
            return Ok(Some("c'est le rôle non vérifié du captcha"));
        }
        Ok(_) => {}
        Err(error) => {
            tracing::error!(%error, guild_id, "rôle non vérifié du captcha illisible");
            return Ok(Some("rôle non vérifié du captcha illisible"));
        }
    }
    let is_harmless = if newcomer
        .server()
        .roles
        .iter()
        .any(|role| role.id == role_id)
    {
        is_harmless(newcomer.server(), role_id)
    } else {
        let now = server::read_again(guild_id).await?;
        now.as_ref()
            .as_ref()
            .is_some_and(|server| is_harmless(server, role_id))
    };
    if !is_harmless {
        return Ok(Some("il donne la permission Administrateur"));
    }
    if !reach.may_give(role_id) {
        return Ok(Some(
            "hors de portée : « Gérer les rôles » manquant, rôle au-dessus de celui de Kotbo ou géré par une intégration",
        ));
    }
    if !newcomer.member.has_role(role_id) {
        let reason = said(spoken_on(db, guild_id).await, "x6_welcome_reason_autorole");
        roles::give(guild_id, newcomer.user_id(), role_id, &reason).await?;
    }
    Ok(None)
}

/// A role that can be given alone: neither the one everybody has nor an administrator's.
pub fn is_harmless(server: &Server, role_id: &str) -> bool {
    let role = server.roles.iter().find(|role| role.id == role_id);
    role.is_some_and(|role| !server.is_everyone(role) && !role.grants(ADMINISTRATOR))
}
