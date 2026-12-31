//! The roles a click is enough to take.
use base_discord::{
    DiscordError,
    rights::{
        permissions::{
            ADMINISTRATOR, BAN_MEMBERS, KICK_MEMBERS, MANAGE_CHANNELS, MANAGE_GUILD,
            MANAGE_MESSAGES, MANAGE_NICKNAMES, MANAGE_ROLES, MANAGE_WEBHOOKS, MENTION_EVERYONE,
            MODERATE_MEMBERS,
        },
        reach::{BotReach, by_height, top_role},
    },
    server_content::server::{Member, Role, Server},
};

/// What such a role never gives: its panel would hand out the moderation of the server.
const SENSITIVE: u128 = ADMINISTRATOR
    | MANAGE_GUILD
    | MANAGE_ROLES
    | MANAGE_CHANNELS
    | MANAGE_WEBHOOKS
    | MANAGE_MESSAGES
    | MANAGE_NICKNAMES
    | BAN_MEMBERS
    | KICK_MEMBERS
    | MODERATE_MEMBERS
    | MENTION_EVERYONE;

/// Whether the role can be taken so: within the reach of the bot, without power, and below
/// the member who offers it (`offered_by`).
pub async fn can_be_taken(
    server: &Server,
    role: &Role,
    offered_by: Option<&Member>,
) -> Result<bool, DiscordError> {
    if role.permissions() & SENSITIVE != 0 {
        return Ok(false);
    }
    let is_below = |member: &Member| {
        server.is_owner(member)
            || top_role(server, member).is_some_and(|top| by_height(role, top).is_lt())
    };
    if !offered_by.is_none_or(is_below) {
        return Ok(false);
    }
    let reach = BotReach::with_roles(server.id(), &[&role.id]).await?;
    Ok(reach.may_give(&role.id))
}
