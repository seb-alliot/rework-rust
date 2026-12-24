//! What the bot changes on a server.
use reqwest::Method;
use runique::prelude::{Deserialize, serde_json::json};

use super::api::{change, read};
use crate::discord::{
    DiscordError, rights::permissions::VIEW_CHANNEL, server_content::server::Channel,
};

/// Whom a rule of a channel is about.
#[derive(Clone, Copy)]
pub enum Target<'a> {
    Role(&'a str),
    Member(&'a str),
}

impl<'a> Target<'a> {
    pub fn id(self) -> &'a str {
        match self {
            Self::Role(id) | Self::Member(id) => id,
        }
    }

    /// As Discord numbers them.
    pub(crate) fn kind(self) -> u8 {
        match self {
            Self::Role(_) => 0,
            Self::Member(_) => 1,
        }
    }
}

/// Shows a channel to `target`, hides it, or with `None` lets the server's own
/// rules decide. The channel's other rules on them stay.
pub async fn show_channel(
    channel: &Channel,
    target: Target<'_>,
    visible: Option<bool>,
    reason: &str,
) -> Result<(), DiscordError> {
    let (mut allow, mut deny) = channel.rule_of(target.id());
    allow &= !VIEW_CHANNEL;
    deny &= !VIEW_CHANNEL;
    match visible {
        Some(true) => allow |= VIEW_CHANNEL,
        Some(false) => deny |= VIEW_CHANNEL,
        None => {}
    }
    let path = format!("/channels/{}/permissions/{}", channel.id, target.id());
    let rule = json!({
        "type": target.kind(),
        "allow": allow.to_string(),
        "deny": deny.to_string(),
    });
    change(Method::PUT, &path, &rule, reason).await?;
    Ok(())
}

/// Adds a role without any permission; gives its identifier.
pub async fn create_role(guild_id: &str, name: &str, reason: &str) -> Result<String, DiscordError> {
    #[derive(Deserialize)]
    struct Created {
        id: String,
    }

    let role = json!({ "name": name, "permissions": "0" });
    let answer = change(
        Method::POST,
        &format!("/guilds/{guild_id}/roles"),
        &role,
        reason,
    )
    .await?;
    Ok(read::<Created>(answer).await?.id)
}
