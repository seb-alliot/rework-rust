//! One channel, read from Discord and changed there.
use reqwest::Method;
use runique::prelude::{Deserialize, serde_json::json};

use super::server::{self, kind};
use crate::{
    DiscordError,
    requests::{
        api::{as_bot, change},
        changes::{Target, write_rule},
        checked_id,
    },
    rights::permissions,
};
use base_writing::format::is_discord_id;

/// A rule of a channel about a role or a member.
#[derive(Deserialize)]
pub(super) struct Rule {
    /// Discord never gives a role and a member the same one.
    pub(super) id: String,
    #[serde(default, deserialize_with = "permissions::written")]
    pub(super) allow: u128,
    #[serde(default, deserialize_with = "permissions::written")]
    pub(super) deny: u128,
}

/// A channel or a thread as Discord tells it now.
#[derive(Deserialize)]
pub struct Found {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: u8,
    #[serde(default)]
    pub name: String,
    /// Missing for a private conversation.
    pub guild_id: Option<String>,
    pub parent_id: Option<String>,
    #[serde(default)]
    pub topic: Option<String>,
    #[serde(default)]
    permission_overwrites: Vec<Rule>,
}

impl Found {
    /// A plain text channel: what a ticket lives in.
    pub fn is_text(&self) -> bool {
        self.kind == kind::TEXT
    }

    pub fn is_thread(&self) -> bool {
        matches!(
            self.kind,
            kind::ANNOUNCEMENT_THREAD | kind::PUBLIC_THREAD | kind::PRIVATE_THREAD
        )
    }

    /// What the channel allows and denies to a role or a member.
    pub fn rule_of(&self, id: &str) -> (u128, u128) {
        self.permission_overwrites
            .iter()
            .find(|rule| rule.id == id)
            .map_or((0, 0), |rule| (rule.allow, rule.deny))
    }

    /// Whether messages can be posted there.
    pub fn takes_messages(&self) -> bool {
        matches!(
            self.kind,
            kind::TEXT
                | kind::VOICE
                | kind::ANNOUNCEMENT
                | kind::ANNOUNCEMENT_THREAD
                | kind::PUBLIC_THREAD
                | kind::PRIVATE_THREAD
                | kind::STAGE
        )
    }
}

/// The channel `channel_id`; `None` when it is gone or hidden from the bot.
pub async fn read(channel_id: &str) -> Result<Option<Found>, DiscordError> {
    if !is_discord_id(channel_id) {
        return Ok(None);
    }
    match as_bot(&format!("/channels/{channel_id}")).await {
        Ok(found) => Ok(Some(found)),
        Err(DiscordError::Refused(_)) => Ok(None),
        Err(error) => Err(error),
    }
}

/// The channel or the thread `channel_id` when it is of the server `guild_id` and
/// takes messages: `isSendable` in the bot.
pub async fn to_write_in(guild_id: &str, channel_id: &str) -> Result<Option<Found>, DiscordError> {
    let found = read(channel_id).await?;
    Ok(found.filter(|channel| {
        channel.guild_id.as_deref() == Some(guild_id) && channel.takes_messages()
    }))
}

/// Whether the channel or the thread is of the server `guild_id`. An archived
/// thread, or a channel just created, is missing from what is kept of the
/// server: Discord is then asked for it alone.
pub async fn is_of_server(channel_id: &str, guild_id: &str) -> Result<bool, DiscordError> {
    if !is_discord_id(channel_id) {
        return Ok(false);
    }
    let server = server::server(guild_id).await?;
    if (*server)
        .as_ref()
        .is_some_and(|server| server.channel(channel_id).is_some())
    {
        return Ok(true);
    }
    let found = read(channel_id).await?;
    Ok(found.is_some_and(|found| found.guild_id.as_deref() == Some(guild_id)))
}

pub(super) fn path_of(channel_id: &str) -> Result<String, DiscordError> {
    Ok(format!("/channels/{}", checked_id(channel_id)?))
}

/// Renames a channel. Discord allows it twice in ten minutes for each
/// channel: beyond, the wait can outlast our patience and fail.
pub async fn rename(channel_id: &str, name: &str, reason: &str) -> Result<(), DiscordError> {
    let path = path_of(channel_id)?;
    change(Method::PATCH, &path, &json!({ "name": name }), reason).await?;
    Ok(())
}

/// Moves a channel under a category, keeping its own rules.
pub async fn move_under(
    channel_id: &str,
    category_id: &str,
    reason: &str,
) -> Result<(), DiscordError> {
    let path = path_of(channel_id)?;
    let moved = json!({ "parent_id": category_id });
    change(Method::PATCH, &path, &moved, reason).await?;
    Ok(())
}

/// Allows `granted` to `target` in the channel; its other rules stay.
pub async fn allow(channel: &Found, target: Target<'_>, granted: u128) -> Result<(), DiscordError> {
    let (allowed, denied) = channel.rule_of(target.id());
    write_rule(
        &channel.id,
        target,
        (allowed | granted, denied & !granted),
        "",
    )
    .await
}
