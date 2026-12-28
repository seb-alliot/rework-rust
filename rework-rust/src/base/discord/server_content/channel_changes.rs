//! Channels made, changed, copied and removed.
use reqwest::Method;
use runique::prelude::{Deserialize, Serialize};

use super::{
    channel_rules::NewRule,
    channels::{Found, path_of},
};
use crate::{
    DiscordError,
    requests::{
        api::{as_bot, change, read, remove as remove_at},
        checked_id,
    },
};

/// What a channel is set to. What isn't said keeps Discord's own value, or stays
/// as it was in a channel already there.
#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct ChannelSettings {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// One of `server::kind`; a text channel when it isn't said.
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub kind: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub topic: Option<String>,
    /// The category.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position: Option<i64>,
    #[serde(rename = "nsfw", skip_serializing_if = "Option::is_none")]
    pub is_for_adults: Option<bool>,
    /// Between two messages of a member, 0 for no wait.
    #[serde(
        rename = "rate_limit_per_user",
        skip_serializing_if = "Option::is_none"
    )]
    pub seconds_between_messages: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bitrate: Option<u32>,
    /// How many members a voice channel takes, 0 for any number.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_limit: Option<u32>,
    /// All its rules: those it had go.
    #[serde(
        rename = "permission_overwrites",
        skip_serializing_if = "Option::is_none"
    )]
    pub rules: Option<Vec<NewRule>>,
}

pub async fn create(
    guild_id: &str,
    settings: &ChannelSettings,
    reason: &str,
) -> Result<Found, DiscordError> {
    let path = format!("/guilds/{}/channels", checked_id(guild_id)?);
    read(change(Method::POST, &path, settings, reason).await?).await
}

/// Changes a channel. A new name or topic is allowed twice in ten minutes for
/// each channel: beyond, the wait can outlast our patience and fail.
pub async fn edit(
    channel_id: &str,
    settings: &ChannelSettings,
    reason: &str,
) -> Result<(), DiscordError> {
    change(Method::PATCH, &path_of(channel_id)?, settings, reason).await?;
    Ok(())
}

/// Removes a channel or a thread.
pub async fn remove(channel_id: &str, reason: &str) -> Result<(), DiscordError> {
    remove_at(&path_of(channel_id)?, reason).await
}

/// Moves a channel under a category and gives it the category's rules, as
/// `setParent` does in the bot unless it is told not to.
pub async fn move_and_match(
    channel_id: &str,
    category_id: &str,
    reason: &str,
) -> Result<(), DiscordError> {
    let category = settings_of(category_id).await?;
    let moved = ChannelSettings {
        parent_id: Some(category_id.to_owned()),
        rules: category.rules,
        ..ChannelSettings::default()
    };
    edit(channel_id, &moved, reason).await
}

/// Makes the same channel again, empty, with its name, its place and its rules.
pub async fn copy(guild_id: &str, channel_id: &str, reason: &str) -> Result<Found, DiscordError> {
    create(guild_id, &settings_of(channel_id).await?, reason).await
}

/// What a channel is set to now.
pub async fn settings_of(channel_id: &str) -> Result<ChannelSettings, DiscordError> {
    as_bot(&path_of(channel_id)?).await
}
