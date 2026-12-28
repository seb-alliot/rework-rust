//! What the bot changes on a server.
use reqwest::Method;
use runique::prelude::{Deserialize, Serialize};

use super::{
    api::{change, read},
    checked_id,
};
use crate::{DiscordError, rights::permissions::VIEW_CHANNEL, server_content::server::Channel};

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

/// A rule of a channel, as Discord takes one.
#[derive(Serialize)]
struct Rule {
    #[serde(rename = "type")]
    kind: u8,
    allow: String,
    deny: String,
}

/// Writes what a channel allows and denies to `target`, over what it did.
pub async fn write_rule(
    channel_id: &str,
    target: Target<'_>,
    (allow, deny): (u128, u128),
    reason: &str,
) -> Result<(), DiscordError> {
    let path = format!(
        "/channels/{}/permissions/{}",
        checked_id(channel_id)?,
        checked_id(target.id())?
    );
    let rule = Rule {
        kind: target.kind(),
        allow: allow.to_string(),
        deny: deny.to_string(),
    };
    change(Method::PUT, &path, &rule, reason).await?;
    Ok(())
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
    write_rule(&channel.id, target, (allow, deny), reason).await
}

/// Adds a role without any permission; gives its identifier.
pub async fn create_role(guild_id: &str, name: &str, reason: &str) -> Result<String, DiscordError> {
    #[derive(Serialize)]
    struct NewRole<'a> {
        name: &'a str,
        permissions: &'static str,
    }

    #[derive(Deserialize)]
    struct Created {
        id: String,
    }

    let path = format!("/guilds/{}/roles", checked_id(guild_id)?);
    let role = NewRole {
        name,
        permissions: "0",
    };
    let answer = change(Method::POST, &path, &role, reason).await?;
    Ok(read::<Created>(answer).await?.id)
}
