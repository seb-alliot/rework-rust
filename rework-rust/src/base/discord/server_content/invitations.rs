//! The invitations to a server.
use reqwest::Method;
use runique::prelude::{Deserialize, Serialize};

use super::{channels::path_of, server::User};
use crate::{
    DiscordError,
    requests::{
        api::{as_bot, change, read, remove as remove_at},
        checked_id,
    },
};

/// How long an invitation serves, and for how many.
#[derive(Clone, Copy, Default, Serialize)]
pub struct NewInvitation {
    /// In seconds, 0 for ever.
    pub max_age: u32,
    /// 0 for any number.
    pub max_uses: u32,
    /// Whether who comes leaves again without a role.
    pub temporary: bool,
    /// Whether another one is made even when the same is already there.
    pub unique: bool,
}

#[derive(Deserialize)]
pub struct Invitation {
    pub code: String,
    /// 0 to a server, 1 to a group of friends, 2 to a friend.
    #[serde(default, rename = "type")]
    pub kind: u8,
    #[serde(default)]
    pub guild: Option<Place>,
    #[serde(default)]
    pub channel: Option<Place>,
    #[serde(default)]
    pub inviter: Option<User>,
    // Given for the server's own invitations only.
    #[serde(default)]
    pub uses: Option<u32>,
    #[serde(default)]
    pub max_uses: Option<u32>,
    #[serde(default)]
    pub max_age: Option<u32>,
    #[serde(default)]
    pub temporary: bool,
    /// In ISO 8601.
    #[serde(default)]
    pub created_at: Option<String>,
    #[serde(default)]
    pub expires_at: Option<String>,
}

impl Invitation {
    pub fn url(&self) -> String {
        format!("https://discord.gg/{}", self.code)
    }
}

/// The server or the channel an invitation leads to.
#[derive(Deserialize)]
pub struct Place {
    pub id: String,
    #[serde(default)]
    pub name: Option<String>,
}

pub async fn create(
    channel_id: &str,
    invitation: NewInvitation,
    reason: &str,
) -> Result<Invitation, DiscordError> {
    let path = format!("{}/invites", path_of(channel_id)?);
    read(change(Method::POST, &path, &invitation, reason).await?).await
}

pub async fn of_server(guild_id: &str) -> Result<Vec<Invitation>, DiscordError> {
    as_bot(&format!("/guilds/{}/invites", checked_id(guild_id)?)).await
}

pub async fn of_channel(channel_id: &str) -> Result<Vec<Invitation>, DiscordError> {
    as_bot(&format!("{}/invites", path_of(channel_id)?)).await
}

/// The invitation with this code, to any server; `None` when it leads nowhere.
pub async fn read_one(code: &str) -> Result<Option<Invitation>, DiscordError> {
    match as_bot(&path_to(code)?).await {
        Ok(invitation) => Ok(Some(invitation)),
        Err(DiscordError::Refused(404)) => Ok(None),
        Err(error) => Err(error),
    }
}

/// Removes an invitation; one already gone is no failure.
pub async fn remove(code: &str, reason: &str) -> Result<(), DiscordError> {
    match remove_at(&path_to(code)?, reason).await {
        Ok(()) | Err(DiscordError::Refused(404)) => Ok(()),
        Err(error) => Err(error),
    }
}

/// A code holds letters, digits and dashes: anything else would lead elsewhere.
fn path_to(code: &str) -> Result<String, DiscordError> {
    let is_plain = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_');
    if code.is_empty() || !code.bytes().all(is_plain) {
        return Err(DiscordError::Refused(404));
    }
    Ok(format!("/invites/{code}"))
}
