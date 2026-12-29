//! What the bot itself may do on a server: the pages warn of a role or an
//! event Discord would refuse it.
use runique::prelude::{
    Arc,
    serde_json::{Value, json},
};

use super::permissions::{
    ADMINISTRATOR, CONNECT, CREATE_EVENTS, MANAGE_CHANNELS, MANAGE_ROLES, VIEW_CHANNEL,
};
use crate::server_content::server::{self, Channel, Member, Role, Server, kind};

pub struct BotRights {
    /// The bot as a member; `None` when Discord doesn't tell about it.
    bot: Option<Arc<Option<Member>>>,
    can_manage_roles: bool,
    /// The place of its highest role: it gives those below only.
    top_position: i64,
    /// `None` when Discord doesn't tell about the bot.
    pub can_create_events: Option<bool>,
}

impl BotRights {
    /// Which roles the bot can give.
    pub fn over_roles(&self) -> Value {
        json!({
            "canManageRoles": self.can_manage_roles,
            "topPosition": self.top_position,
        })
    }

    /// Whether the bot can give the role by itself: it exists, it isn't an
    /// integration's, it is below the bot's own and doesn't make an
    /// administrator.
    pub fn can_give(&self, server: &Server, role_id: &str) -> bool {
        server
            .roles
            .iter()
            .any(|role| role.id == role_id && self.is_over(role) && !role.grants(ADMINISTRATOR))
    }

    /// Whether Discord lets the bot give the role or change it, whatever it
    /// grants.
    pub fn is_over(&self, role: &Role) -> bool {
        !role.managed && self.can_manage_roles && role.position < self.top_position
    }

    /// Whether Discord lets the bot rename or remove the channel; not when it
    /// doesn't tell about the bot.
    pub fn manages(&self, server: &Server, channel: &Channel) -> bool {
        let mut needed = VIEW_CHANNEL | MANAGE_CHANNELS;
        if matches!(channel.kind, kind::VOICE | kind::STAGE) {
            needed |= CONNECT;
        }
        let bot = self.bot.as_deref().and_then(Option::as_ref);
        bot.is_some_and(|bot| server.allows(&channel.id, bot, needed))
    }

    /// Whether the bot's roles give it `needed` on the whole server; `None` when Discord
    /// doesn't tell about the bot.
    pub fn grants(&self, server: &Server, needed: u128) -> Option<bool> {
        let bot = self.bot.as_deref().and_then(Option::as_ref);
        bot.map(|bot| server.grants(bot, needed))
    }

    /// Those of `needed` the bot lacks in the channel; none when Discord
    /// doesn't tell about the bot.
    pub fn lacks_in(
        &self,
        server: &Server,
        channel_id: &str,
        needed: &[(&'static str, u128)],
    ) -> Vec<&'static str> {
        let Some(bot) = self.bot.as_deref().and_then(Option::as_ref) else {
            return Vec::new();
        };
        needed
            .iter()
            .filter(|(_, permission)| !server.allows(channel_id, bot, *permission))
            .map(|(name, _)| *name)
            .collect()
    }
}

/// `None` for a server Discord doesn't show.
pub async fn on_server(guild_id: &str) -> Option<BotRights> {
    let known = server::server(guild_id).await.ok()?;
    let known = (*known).as_ref()?;
    let asked = match server::bot_id().await {
        Ok(bot_id) => server::member(guild_id, &bot_id).await.ok(),
        Err(_) => None,
    };
    let bot = asked.as_deref().and_then(Option::as_ref);
    let highest = bot.and_then(|bot| known.roles_of(bot).map(|role| role.position).max());
    Some(BotRights {
        can_manage_roles: bot.is_some_and(|bot| known.grants(bot, MANAGE_ROLES)),
        top_position: highest.unwrap_or(0),
        can_create_events: bot.map(|bot| known.grants(bot, CREATE_EVENTS)),
        bot: asked.clone(),
    })
}
