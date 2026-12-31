//! The choices that give a role, take it back, or do one or the other.
use runique::prelude::{Arc, tokio, tracing};

use super::exclusive;
use crate::joined_roles::is_harmless;
use base_discord::{
    DiscordError,
    members::roles,
    rights::reach::top_role,
    server_content::server::{self, Member, Role, Server},
};
use base_writing::sent_values::Filled;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    sending::calls::ComponentCall,
};
use entities_servers::welcome_menu_page::Model as Page;

/// The server and the bot in it, as known a few seconds ago.
pub struct Around {
    server: Arc<Option<Server>>,
    bot: Arc<Option<Member>>,
}

impl Around {
    async fn read(guild_id: &str) -> Result<Self, DiscordError> {
        let bot_id = server::bot_id().await?;
        let bot = server::member(guild_id, &bot_id);
        let (server, bot) = tokio::try_join!(server::server(guild_id), bot)?;
        Ok(Self { server, bot })
    }

    fn both(&self) -> Option<(&Server, &Member)> {
        (*self.server).as_ref().zip((*self.bot).as_ref())
    }

    pub fn role(&self, role_id: &str) -> Option<&Role> {
        let (server, _) = self.both()?;
        server.roles.iter().find(|role| role.id == role_id)
    }

    /// Whether the role is an integration's, or not below the highest one of the bot.
    pub fn is_out_of_reach(&self, role: &Role) -> bool {
        let top = self.both().and_then(|(server, bot)| top_role(server, bot));
        role.managed || top.is_none_or(|top| role.position >= top.position)
    }
}

/// What a click is about, once the role can be changed.
pub struct Click<'a> {
    pub call: &'a ComponentCall,
    pub guild_id: &'a str,
    pub page: &'a Page,
    pub role_id: &'a str,
    pub around: &'a Around,
}

/// Changes the roles of who clicked; gives what they are told.
pub async fn change(call: &ComponentCall, guild_id: &str, page: &Page) -> String {
    let role_id = page.role_id.filled();
    let Some(role_id) = role_id.filter(|_| call.member.is_some()) else {
        return said(call.lang, "x6_wthread_btn_misconfigured");
    };
    let done = match Around::read(guild_id).await {
        Ok(around) => {
            let click = Click {
                call,
                guild_id,
                page,
                role_id,
                around: &around,
            };
            click.change().await
        }
        Err(error) => Err(base_discord::Refusal::from(error).into()),
    };
    done.unwrap_or_else(|failure| {
        tracing::warn!(%failure, guild_id, user_id = call.user_id, role_id, "rôle du menu d'accueil non changé");
        said(call.lang, "x6_wthread_role_error")
    })
}

impl Click<'_> {
    async fn change(&self) -> Result<String, Failed> {
        let lang = self.call.lang;
        let Some((server, _)) = self.around.both() else {
            return Ok(said(lang, "x6_wthread_role_missing"));
        };
        let Some(role) = self.around.role(self.role_id) else {
            return Ok(said(lang, "x6_wthread_role_missing"));
        };
        if self.around.is_out_of_reach(role) {
            return Ok(said(lang, "x6_wthread_role_unmanageable"));
        }
        if !is_harmless(server, self.role_id) {
            return Ok(said(lang, "x6_wthread_role_admin"));
        }

        let has_role = self.call.role_ids.iter().any(|id| id == self.role_id);
        let name = match (self.page.role_action.as_str(), has_role) {
            ("EXCLUSIVE", _) => return exclusive::choose(self).await,
            ("REMOVE", false) => "x6_wthread_not_have",
            ("REMOVE" | "TOGGLE", true) => {
                self.take().await?;
                "x6_wthread_removed"
            }
            (_, true) => "x6_wthread_already_have",
            (_, false) => {
                self.give("").await?;
                "x6_wthread_added"
            }
        };
        Ok(self.said_of(name, self.role_id))
    }

    /// The text `name` about a role.
    pub fn said_of(&self, name: &str, role_id: &str) -> String {
        let role = format!("<@&{role_id}>");
        said_with(self.call.lang, name, &[("role", &role)])
    }

    pub async fn give(&self, reason: &str) -> Result<(), Failed> {
        let given = roles::give(self.guild_id, &self.call.user_id, self.role_id, reason).await;
        Ok(given.map_err(base_discord::Refusal::from)?)
    }

    async fn take(&self) -> Result<(), Failed> {
        let taken = roles::take(self.guild_id, &self.call.user_id, self.role_id, "").await;
        Ok(taken.map_err(base_discord::Refusal::from)?)
    }
}
