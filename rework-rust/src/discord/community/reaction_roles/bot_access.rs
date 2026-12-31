//! What the bot may give on a server, and why it can't give a role (`roleBlocker` of
//! `packages/contracts`, which the dashboard applies too).
use runique::prelude::{Arc, tokio};

use base_discord::{
    DiscordError,
    rights::{
        permissions::{ADMINISTRATOR, MANAGE_ROLES},
        reach::{by_height, top_role},
    },
    server_content::server::{self, Member, Role, Server},
};

#[derive(Clone, Copy)]
pub enum Blocker {
    Missing,
    Managed,
    NoPermission,
    TooHigh,
}

/// A server and the bot in it.
pub struct BotAccess {
    server: Arc<Option<Server>>,
    bot: Arc<Option<Member>>,
}

impl BotAccess {
    /// As known a few seconds ago.
    pub async fn kept(guild_id: &str) -> Result<Self, DiscordError> {
        let bot_id = server::bot_id().await?;
        let bot = server::member(guild_id, &bot_id);
        let (server, bot) = tokio::try_join!(server::server(guild_id), bot)?;
        Ok(Self { server, bot })
    }

    /// As it is now, for the write that follows too.
    pub async fn now(guild_id: &str) -> Result<Self, DiscordError> {
        let bot_id = server::bot_id().await?;
        let bot = server::read_member_again(guild_id, &bot_id);
        let (server, bot) = tokio::try_join!(server::read_again(guild_id), bot)?;
        Ok(Self { server, bot })
    }

    /// Refused when Discord shows neither: that says nothing of a role.
    fn both(&self) -> Result<(&Server, &Member), DiscordError> {
        let both = (*self.server).as_ref().zip((*self.bot).as_ref());
        both.ok_or(DiscordError::Refused(404))
    }

    pub fn owner_id(&self) -> Option<&str> {
        (*self.server).as_ref().map(Server::owner_id)
    }

    pub fn role(&self, role_id: &str) -> Option<&Role> {
        let server = (*self.server).as_ref()?;
        server.roles.iter().find(|role| role.id == role_id)
    }

    /// Why the bot can neither give nor take the role; `None` when it can.
    pub fn blocker(&self, role_id: &str) -> Result<Option<Blocker>, DiscordError> {
        let (server, bot) = self.both()?;
        let Some(role) = self.role(role_id) else {
            return Ok(Some(Blocker::Missing));
        };
        let is_above =
            |role: &Role| top_role(server, bot).is_some_and(|top| by_height(top, role).is_gt());
        Ok(if role.managed {
            Some(Blocker::Managed)
        } else if !server.grants(bot, MANAGE_ROLES) {
            Some(Blocker::NoPermission)
        } else if !is_above(role) {
            Some(Blocker::TooHigh)
        } else {
            None
        })
    }

    /// Whether a button may give the role: never an administrator's, which goes by the
    /// Admin Lock, nor the one everybody has.
    pub fn may_be_given_by_button(&self, role_id: &str) -> bool {
        let server = (*self.server).as_ref();
        server
            .zip(self.role(role_id))
            .is_some_and(|(server, role)| !server.is_everyone(role) && !role.grants(ADMINISTRATOR))
    }
}
