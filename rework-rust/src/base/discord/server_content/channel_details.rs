//! One channel with all its settings, for the sheet that shows them.
use runique::prelude::Deserialize;

use crate::{DiscordError, requests::api::as_bot, rights::permissions};
use base_writing::format::is_discord_id;

/// What isn't said of a kind of channel is `None`.
#[derive(Deserialize)]
pub struct ChannelDetails {
    #[serde(rename = "type")]
    pub kind: u8,
    #[serde(default)]
    pub name: String,
    pub guild_id: Option<String>,
    pub parent_id: Option<String>,
    pub topic: Option<String>,
    #[serde(default)]
    pub nsfw: bool,
    /// In seconds.
    #[serde(default)]
    pub rate_limit_per_user: Option<i64>,
    #[serde(default)]
    pub position: i64,
    pub bitrate: Option<i64>,
    pub user_limit: Option<i64>,
    /// In minutes.
    pub default_auto_archive_duration: Option<i64>,
    #[serde(default)]
    permission_overwrites: Vec<Exception>,
}

/// What a channel allows and denies to a role or a member.
#[derive(Deserialize)]
struct Exception {
    id: String,
    #[serde(rename = "type")]
    kind: u8,
    #[serde(default, deserialize_with = "permissions::written")]
    allow: u128,
    #[serde(default, deserialize_with = "permissions::written")]
    deny: u128,
}

impl ChannelDetails {
    /// The roles it has a rule for, with how many permissions are allowed and
    /// denied to each.
    pub fn rules_of_roles(&self) -> impl Iterator<Item = (&str, usize, usize)> {
        const ROLE: u8 = 0;
        self.permission_overwrites
            .iter()
            .filter(|rule| rule.kind == ROLE)
            .map(|rule| {
                let count = |permissions| permissions::names(permissions).len();
                (rule.id.as_str(), count(rule.allow), count(rule.deny))
            })
    }
}

/// The channel `channel_id` of the server `guild_id`; `None` when it is gone,
/// hidden from the bot or of another server.
pub async fn read(
    guild_id: &str,
    channel_id: &str,
) -> Result<Option<ChannelDetails>, DiscordError> {
    if !is_discord_id(channel_id) {
        return Ok(None);
    }
    let found: Result<ChannelDetails, _> = as_bot(&format!("/channels/{channel_id}")).await;
    match found {
        Ok(channel) => {
            Ok(Some(channel).filter(|channel| channel.guild_id.as_deref() == Some(guild_id)))
        }
        Err(DiscordError::Refused(403 | 404)) => Ok(None),
        Err(error) => Err(error),
    }
}
