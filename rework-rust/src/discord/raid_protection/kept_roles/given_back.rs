//! Giving the roles back. All is checked again on return: the settings, the ranks and the
//! permissions of the roles may have changed since the departure.
use runique::chrono::TimeDelta;
use runique::prelude::*;

use super::{is_kept, staff};
use crate::refused;
use base_database::db::{now, read_column};
use base_discord::{
    DiscordError,
    members::roles,
    rights::{
        permissions::{
            ADMINISTRATOR, BAN_MEMBERS, KICK_MEMBERS, MANAGE_CHANNELS, MANAGE_EVENTS,
            MANAGE_EXPRESSIONS, MANAGE_GUILD, MANAGE_MESSAGES, MANAGE_NICKNAMES, MANAGE_ROLES,
            MANAGE_THREADS, MANAGE_WEBHOOKS, MENTION_EVERYONE, MODERATE_MEMBERS,
        },
        reach::BotReach,
    },
    server_content::server::{self, Member},
};
use discord_shared::failures::Failed;
use entities_protection::{
    member_role_snapshot::{Column, Entity},
    raid_protection_config::Model,
};
use entities_servers::guild;

const WHY: &str = "Rôles rendus au retour du membre";

/// Given back without anybody deciding it, they would put a former member of the staff in
/// charge again, or an account stolen meanwhile.
const SENSITIVE: u128 = ADMINISTRATOR
    | MANAGE_GUILD
    | MANAGE_ROLES
    | MANAGE_CHANNELS
    | MANAGE_WEBHOOKS
    | MANAGE_EXPRESSIONS
    | MANAGE_MESSAGES
    | MANAGE_THREADS
    | MANAGE_NICKNAMES
    | MANAGE_EVENTS
    | BAN_MEMBERS
    | KICK_MEMBERS
    | MODERATE_MEMBERS
    | MENTION_EVERYONE;

/// Gives the member the roles they left with, then forgets them. They stay kept as long as
/// the bot can't give them.
pub async fn give_back(engine: &AEngine, settings: &Model, member: &Member) -> Result<(), Failed> {
    if !settings.role_persist_enabled || member.user.bot {
        return Ok(());
    }
    let db = &engine.db;
    let (guild_id, user_id) = (settings.guild_id.as_str(), member.id());
    let kept = search!(Entity => GuildId eq guild_id, UserId eq user_id)
        .first(db)
        .await?;
    let Some(kept) = kept else {
        return Ok(());
    };
    let most = TimeDelta::days(settings.role_persist_max_days.into());
    if now() - kept.left_at > most {
        return forget(db, guild_id, user_id).await;
    }

    let role_ids = kept.role_ids.unwrap_or_default();
    let named: Vec<&str> = role_ids.iter().map(String::as_str).collect();
    let reach = BotReach::on(guild_id).await.map_err(refused)?;
    if !reach.has(MANAGE_ROLES) {
        tracing::warn!(
            guild_id,
            user_id,
            "rôles non rendus, « Gérer les rôles » manque au bot"
        );
        return Ok(());
    }
    let is_of_staff =
        settings.role_persist_staff && !staff::is_barred(engine, guild_id, user_id).await?;
    let server = server::server(guild_id).await.map_err(refused)?;
    let Some(server) = (*server).as_ref() else {
        return Ok(());
    };
    // Those of a verification are given by it alone, or coming back would be a way around.
    let verified: Option<Option<String>> = read_column::<guild::Entity, _>(
        db,
        guild::Column::VerificationRoleId,
        (guild::Column::Id, guild_id),
    )
    .await?;
    let of_verification = [
        settings.captcha_unverified_role_id.as_deref(),
        settings.captcha_verified_role_id.as_deref(),
        verified.as_ref().and_then(|role_id| role_id.as_deref()),
    ];
    let given = server.roles.iter().filter(|role| {
        let role_id = role.id.as_str();
        named.contains(&role_id)
            && is_kept(settings, server, role)
            && !of_verification.contains(&Some(role_id))
            && (is_of_staff || !role.grants(SENSITIVE))
            && !member.has_role(role_id)
            && reach.may_give(role_id)
    });
    let given: Vec<&str> = given.map(|role| role.id.as_str()).collect();
    if let Err(error) = give(guild_id, user_id, &given).await {
        tracing::error!(%error, guild_id, user_id, "rôles non rendus au retour du membre");
        return Ok(());
    }
    if is_of_staff && !given.is_empty() {
        staff::enter_again(engine, guild_id, user_id, &given).await;
    }
    forget(db, guild_id, user_id).await
}

/// One by one: the welcome gives its own at the same time, and writing the whole list would
/// take them back.
async fn give(guild_id: &str, user_id: &str, role_ids: &[&str]) -> Result<(), DiscordError> {
    for role_id in role_ids {
        roles::give(guild_id, user_id, role_id, WHY).await?;
    }
    Ok(())
}

async fn forget(db: &ADb, guild_id: &str, user_id: &str) -> Result<(), Failed> {
    Entity::delete_many()
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::UserId.eq(user_id))
        .exec(db)
        .await?;
    Ok(())
}
