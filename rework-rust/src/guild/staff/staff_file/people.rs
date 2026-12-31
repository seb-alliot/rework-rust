//! Who a member of the staff is on Discord, kept on their line.
use runique::prelude::tracing;

use super::Team;
use base_discord::{DiscordError, server_content::server};
use base_discord_people::identities::{account_avatar, avatar_of};

const AVATAR_SIZE: u16 = 128;

/// What is known of someone; what isn't stays as it was written.
#[derive(Default)]
pub struct Known {
    pub tag: Option<String>,
    pub username: Option<String>,
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
}

impl Known {
    fn has_name(&self) -> bool {
        [&self.username, &self.display_name]
            .into_iter()
            .flatten()
            .any(|name| !name.is_empty())
    }

    /// Asks Discord for who was only given by their identifier. A silent Discord costs
    /// their name, nothing more.
    pub(crate) async fn completed(self, team: &Team, user_id: &str) -> Self {
        if self.has_name() {
            return self;
        }
        let found = match on_server(&team.guild_id, user_id).await {
            Ok(Some(found)) => found,
            Ok(None) => return self,
            Err(error) => {
                tracing::warn!(%error, user_id, "membre du staff ajouté sans son nom");
                return self;
            }
        };
        Self {
            tag: self.tag.or(found.tag),
            avatar_url: self.avatar_url.or(found.avatar_url),
            ..found
        }
    }
}

/// Who `user_id` is on the server, else on Discord; `None` when there is no such
/// account.
pub async fn on_server(guild_id: &str, user_id: &str) -> Result<Option<Known>, DiscordError> {
    let member = server::member(guild_id, user_id).await?;
    if let Some(member) = (*member).as_ref() {
        return Ok(Some(Known {
            tag: Some(member.user.tag()),
            username: Some(member.user.username.clone()),
            display_name: Some(member.shown_name().to_string()),
            avatar_url: avatar_of(guild_id, member, AVATAR_SIZE),
        }));
    }
    let account = server::ask_user(user_id).await?;
    Ok(account.map(|account| Known {
        tag: Some(account.tag()),
        avatar_url: account_avatar(&account, AVATAR_SIZE),
        display_name: account
            .global_name
            .clone()
            .filter(|name| !name.is_empty())
            .or_else(|| Some(account.username.clone())),
        username: Some(account.username),
    }))
}
