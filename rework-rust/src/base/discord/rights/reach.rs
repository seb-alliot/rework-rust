//! Whom and what the bot reaches on a server: Discord lets it act only on those
//! below its highest role.
use std::cmp::Ordering;

use runique::prelude::Arc;

use super::permissions::{
    ADMINISTRATOR, BAN_MEMBERS, KICK_MEMBERS, MANAGE_NICKNAMES, MANAGE_ROLES, MODERATE_MEMBERS,
};
use crate::{
    DiscordError,
    server_content::server::{self, Member, Role, Server},
};

/// A server and the bot in it.
pub struct BotReach {
    server: Arc<Option<Server>>,
    bot: Arc<Option<Member>>,
}

impl BotReach {
    /// Refused when the bot isn't on the server.
    pub async fn on(guild_id: &str) -> Result<Self, DiscordError> {
        let bot_id = server::bot_id().await?;
        let reach = Self {
            server: server::server(guild_id).await?,
            bot: server::member(guild_id, &bot_id).await?,
        };
        reach.both().map(|_| ()).ok_or(DiscordError::Refused(404))?;
        Ok(reach)
    }

    /// [`BotReach::on`], asking again when the server as kept doesn't have the
    /// roles yet: one was just made.
    pub async fn with_roles(guild_id: &str, role_ids: &[&str]) -> Result<Self, DiscordError> {
        let mut reach = Self::on(guild_id).await?;
        if !role_ids.iter().all(|id| reach.role(id).is_some()) {
            reach.server = Arc::new(server::ask_server(guild_id).await?);
        }
        Ok(reach)
    }

    fn both(&self) -> Option<(&Server, &Member)> {
        Some(((*self.server).as_ref()?, (*self.bot).as_ref()?))
    }

    fn role(&self, role_id: &str) -> Option<&Role> {
        let (server, _) = self.both()?;
        server.roles.iter().find(|role| role.id == role_id)
    }

    pub fn has(&self, needed: u128) -> bool {
        self.both()
            .is_some_and(|(server, bot)| server.grants(bot, needed))
    }

    /// Whether the server has the role.
    pub fn knows(&self, role_id: &str) -> bool {
        self.role(role_id).is_some()
    }

    /// Whether the bot can change the role itself: its name, its permissions,
    /// its place. The one everybody has can be too.
    pub fn may_change(&self, role_id: &str) -> bool {
        let Some((server, bot)) = self.both() else {
            return false;
        };
        let (Some(role), Some(highest)) = (self.role(role_id), top_role(server, bot)) else {
            return false;
        };
        self.has(MANAGE_ROLES) && by_height(highest, role).is_gt()
    }

    /// Whether the bot can give the role or take it back: not the one everybody
    /// has, nor an integration's.
    pub fn may_give(&self, role_id: &str) -> bool {
        let is_given_by_hand = |(server, _): (&Server, &Member)| {
            self.role(role_id)
                .is_some_and(|role| !role.managed && !server.is_everyone(role))
        };
        self.both().is_some_and(is_given_by_hand) && self.may_change(role_id)
    }

    /// Whether the member is below the bot; neither the owner nor the bot.
    pub fn is_over(&self, target: &Member) -> bool {
        let Some((server, bot)) = self.both() else {
            return false;
        };
        bot.id() != target.id()
            && !server.is_owner(target)
            && match (top_role(server, bot), top_role(server, target)) {
                (Some(own), Some(theirs)) => by_height(own, theirs).is_gt(),
                _ => false,
            }
    }

    pub fn may_kick(&self, target: &Member) -> bool {
        self.has(KICK_MEMBERS) && self.is_over(target)
    }

    pub fn may_ban(&self, target: &Member) -> bool {
        self.has(BAN_MEMBERS) && self.is_over(target)
    }

    /// Discord never lets an administrator be silenced.
    pub fn may_time_out(&self, target: &Member) -> bool {
        let is_admin = self
            .both()
            .is_none_or(|(server, _)| server.grants(target, ADMINISTRATOR));
        !is_admin && self.has(MODERATE_MEMBERS) && self.is_over(target)
    }

    pub fn may_rename(&self, target: &Member) -> bool {
        self.has(MANAGE_NICKNAMES) && self.is_over(target)
    }
}

/// Whether `moderator` is above `target`: the owner above all, the others by
/// their highest role.
pub fn outranks(server: &Server, moderator: &Member, target: &Member) -> bool {
    if server.is_owner(target) || moderator.id() == target.id() {
        return false;
    }
    if server.is_owner(moderator) {
        return true;
    }
    match (top_role(server, moderator), top_role(server, target)) {
        (Some(own), Some(theirs)) => by_height(own, theirs).is_gt(),
        _ => false,
    }
}

/// The member's highest role, the one everybody has when they have no other.
pub fn top_role<'a>(server: &'a Server, member: &Member) -> Option<&'a Role> {
    server.roles_of(member).max_by(|a, b| by_height(a, b))
}

/// The higher role is the greater; at the same place, the older one is above.
pub fn by_height(a: &Role, b: &Role) -> Ordering {
    let age = |role: &Role| role.id.parse::<u64>().unwrap_or(0);
    a.position
        .cmp(&b.position)
        .then_with(|| age(b).cmp(&age(a)))
}

/// The one that has the role; `None` once the role is gone.
pub async fn home_of_role<'a>(
    servers: &'a [String],
    role_id: &str,
) -> Result<Option<&'a str>, DiscordError> {
    for guild_id in servers {
        match BotReach::with_roles(guild_id, &[role_id]).await {
            Ok(reach) if reach.knows(role_id) => return Ok(Some(guild_id)),
            // The bot isn't there.
            Ok(_) | Err(DiscordError::Refused(404)) => {}
            Err(error) => return Err(error),
        }
    }
    Ok(None)
}
