//! One channel, read from Discord and changed there.
use reqwest::Method;
use runique::prelude::{Deserialize, serde_json::json};

use super::{
    DiscordError,
    api::{as_bot, change},
    changes::Target,
    permissions,
    server::kind,
};

/// A rule of a channel about a role or a member.
#[derive(Deserialize)]
struct Rule {
    id: String,
    #[serde(default)]
    allow: String,
    #[serde(default)]
    deny: String,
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
    permission_overwrites: Vec<Rule>,
}

impl Found {
    /// A plain text channel: what a ticket lives in.
    pub fn is_text(&self) -> bool {
        self.kind == kind::TEXT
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
    match as_bot(&format!("/channels/{channel_id}")).await {
        Ok(found) => Ok(Some(found)),
        Err(DiscordError::Refused(_)) => Ok(None),
        Err(error) => Err(error),
    }
}

/// Renames a channel. Discord allows it twice in ten minutes for each
/// channel: beyond, the wait can outlast our patience and fail.
pub async fn rename(channel_id: &str, name: &str, reason: &str) -> Result<(), DiscordError> {
    let path = format!("/channels/{channel_id}");
    change(Method::PATCH, &path, &json!({ "name": name }), reason).await?;
    Ok(())
}

/// Moves a channel under a category, keeping its own rules.
pub async fn move_under(
    channel_id: &str,
    category_id: &str,
    reason: &str,
) -> Result<(), DiscordError> {
    let path = format!("/channels/{channel_id}");
    let moved = json!({ "parent_id": category_id });
    change(Method::PATCH, &path, &moved, reason).await?;
    Ok(())
}

/// Allows `granted` to `target` in the channel; its other rules stay.
pub async fn allow(channel: &Found, target: Target<'_>, granted: u128) -> Result<(), DiscordError> {
    let rule = channel
        .permission_overwrites
        .iter()
        .find(|rule| rule.id == target.id());
    let (allowed, denied) = rule.map_or((0, 0), |rule| {
        (
            permissions::parse(&rule.allow),
            permissions::parse(&rule.deny),
        )
    });
    let path = format!("/channels/{}/permissions/{}", channel.id, target.id());
    let rule = json!({
        "type": target.kind(),
        "allow": (allowed | granted).to_string(),
        "deny": (denied & !granted).to_string(),
    });
    change(Method::PUT, &path, &rule, "").await?;
    Ok(())
}
