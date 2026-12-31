//! Channels made, changed, copied and removed.
use reqwest::Method;
use runique::prelude::{Deserialize, Serialize, serde_json::json};

use super::{
    channel_rules::NewRule,
    channels::{Found, path_of},
};
use crate::{
    DiscordError, Refusal,
    requests::{
        api::{as_bot, change, change_or_why, read, remove as remove_at},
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
    Ok(create_or_why(guild_id, settings, reason).await?)
}

/// [`create`], with the reason Discord gives for a refusal: a server or a category
/// already full.
pub async fn create_or_why(
    guild_id: &str,
    settings: &ChannelSettings,
    reason: &str,
) -> Result<Found, Refusal> {
    let path = format!("/guilds/{}/channels", checked_id(guild_id)?);
    Ok(read(change_or_why(Method::POST, &path, settings, reason).await?).await?)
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

/// Sets the line shown under the name of a voice channel; an empty one takes it off.
pub async fn set_voice_status(channel_id: &str, status: &str) -> Result<(), Refusal> {
    #[derive(Serialize)]
    struct Shown<'a> {
        status: &'a str,
    }

    let path = format!("{}/voice-status", path_of(channel_id)?);
    change_or_why(Method::PUT, &path, &Shown { status }, "").await?;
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

/// Puts a channel under `category_id`, or out of any, with these rules only.
pub async fn move_with_rules(
    channel_id: &str,
    category_id: Option<&str>,
    rules: &[NewRule],
    reason: &str,
) -> Result<(), DiscordError> {
    let moved = json!({ "parent_id": category_id, "permission_overwrites": rules });
    change(Method::PATCH, &path_of(channel_id)?, &moved, reason).await?;
    Ok(())
}

/// Makes the same channel again, empty, with its name, its place and its rules.
pub async fn copy(guild_id: &str, channel_id: &str, reason: &str) -> Result<Found, DiscordError> {
    create(guild_id, &settings_of(channel_id).await?, reason).await
}

/// [`copy`] under another name.
pub async fn copy_as(
    guild_id: &str,
    channel_id: &str,
    name: &str,
    reason: &str,
) -> Result<Found, Refusal> {
    let settings = ChannelSettings {
        name: Some(name.to_owned()),
        ..settings_of(channel_id).await?
    };
    create_or_why(guild_id, &settings, reason).await
}

/// A channel already there, with all it is set to.
#[derive(Deserialize)]
pub struct SetChannel {
    pub id: String,
    #[serde(flatten)]
    pub settings: ChannelSettings,
}

/// The channels of the server with their settings, the threads left out.
pub async fn settings_of_all(guild_id: &str) -> Result<Vec<SetChannel>, DiscordError> {
    as_bot(&format!("/guilds/{}/channels", checked_id(guild_id)?)).await
}

/// What a channel is set to now.
pub async fn settings_of(channel_id: &str) -> Result<ChannelSettings, DiscordError> {
    as_bot(&path_of(channel_id)?).await
}
