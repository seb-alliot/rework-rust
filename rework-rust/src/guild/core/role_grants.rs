//! Whether who configures may have the bot give a role (`roleGrantGuard.ts`). The bot
//! stands above the staff: without this, a moderator could get a role above their own
//! from a menu of roles or an automatic answer. The rule is Discord's for a member.
use runique::{
    prelude::*,
    translation::{t, tf},
};

use super::access::InGuild;
use base_discord::{
    rights::{
        permissions::{
            ADMINISTRATOR, BAN_MEMBERS, KICK_MEMBERS, MANAGE_CHANNELS, MANAGE_GUILD, MANAGE_ROLES,
            MANAGE_WEBHOOKS, MENTION_EVERYONE, MODERATE_MEMBERS,
        },
        reach::top_role,
    },
    server_content::server::{self, Member, Role, Server},
};
use base_web::response::Failure;

/// The permissions that raise who gets them, with the key of their name.
const CRITICAL: [(u128, &str); 9] = [
    (ADMINISTRATOR, "bot.y1_audit_perm_administrator"),
    (MANAGE_GUILD, "bot.y1_audit_perm_manage_guild"),
    (MANAGE_ROLES, "bot.y1_audit_perm_manage_roles"),
    (MANAGE_CHANNELS, "bot.y1_audit_perm_manage_channels"),
    (MANAGE_WEBHOOKS, "bot.y1_audit_perm_manage_webhooks"),
    (BAN_MEMBERS, "bot.y1_audit_perm_ban_members"),
    (KICK_MEMBERS, "bot.y1_audit_perm_kick_members"),
    (MODERATE_MEMBERS, "api.home_fault_timeout_members"),
    (MENTION_EVERYONE, "bot.y1_audit_perm_mention_everyone"),
];

/// Refuses the first of the roles that `member` could not give by hand. One the server
/// doesn't have is left to who asks.
pub async fn check_may_give(member: &InGuild, role_ids: &[&str]) -> Result<(), Failure> {
    let role_ids: Vec<&str> = role_ids
        .iter()
        .copied()
        .filter(|id| !id.is_empty())
        .collect();
    if role_ids.is_empty() {
        return Ok(());
    }
    let guild_id = member.guild_id.as_str();
    let is_known = |server: &Server, id: &str| server.roles.iter().any(|role| role.id == id);
    let mut server = server::server(guild_id).await?;
    // A role made a moment ago is not in what is kept.
    if let Some(kept) = &*server
        && !role_ids.iter().all(|id| is_known(kept, id))
    {
        server = server::read_again(guild_id).await?;
    }
    let Some(server) = &*server else {
        return Ok(());
    };
    let giver = server::member(guild_id, &member.session.user_id).await?;
    let Some(giver) = &*giver else {
        return Err(refused(&t("api.role_grant_unknown_member")));
    };
    if server.is_owner(giver) || server.grants(giver, ADMINISTRATOR) {
        return Ok(());
    }
    let named = role_ids
        .iter()
        .filter_map(|id| server.roles.iter().find(|role| role.id == *id));
    for role in named {
        check_role(server, giver, role)?;
    }
    Ok(())
}

fn check_role(server: &Server, giver: &Member, role: &Role) -> Result<(), Failure> {
    let highest = top_role(server, giver).map_or(0, |highest| highest.position);
    if role.position >= highest {
        return Err(refused(&tf("api.role_grant_too_high", &[&role.name])));
    }
    let beyond: Vec<_> = CRITICAL
        .iter()
        .filter(|(needed, _)| role.grants(*needed) && !server.grants(giver, *needed))
        .map(|(_, name)| t(name))
        .collect();
    if beyond.is_empty() {
        return Ok(());
    }
    let beyond = beyond.join(", ");
    Err(refused(&tf(
        "api.role_grant_beyond",
        &[&role.name, &beyond],
    )))
}

fn refused(why: &str) -> Failure {
    Failure::refused(StatusCode::FORBIDDEN, why)
}
