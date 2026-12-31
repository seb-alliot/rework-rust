//! A message already in a channel: read, pinned, removed.
use reqwest::Method;
use runique::{
    prelude::{Deserialize, Serialize, serde_json::Value},
    serde::de::IgnoredAny,
};

use super::{IS_CONTAINERS, checked_id, messages_of, path_of};
use crate::{
    DiscordError,
    requests::api::{as_bot, change, change_at, remove as remove_at},
    server_content::expressions::Sticker,
};

#[derive(Deserialize)]
pub struct Posted {
    pub id: String,
    pub channel_id: String,
    pub author: Writer,
    #[serde(default)]
    pub content: String,
    /// In ISO 8601.
    pub timestamp: String,
    #[serde(default)]
    pub edited_timestamp: Option<String>,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    flags: u64,
    #[serde(default)]
    pub attachments: Vec<AttachedToMessage>,
    /// As Discord describes them.
    #[serde(default)]
    pub embeds: Vec<Value>,
    #[serde(default)]
    pub components: Vec<Value>,
    #[serde(default)]
    pub reactions: Vec<Value>,
    /// Set when a webhook wrote it.
    #[serde(default)]
    pub webhook_id: Option<String>,
    /// Discord's number for what the message is: 19 for an answer to another.
    #[serde(default, rename = "type")]
    pub kind: u8,
    /// The message answered to; `None` too once it is gone.
    #[serde(default)]
    pub referenced_message: Option<Box<Posted>>,
    #[serde(default)]
    pub sticker_items: Vec<Sticker>,
}

impl Posted {
    /// Whether it is made of components alone, without a plain text.
    pub fn is_containers(&self) -> bool {
        self.flags & IS_CONTAINERS != 0
    }
}

/// Who wrote a message: an account, or a webhook under any name.
#[derive(Deserialize)]
pub struct Writer {
    pub id: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub global_name: Option<String>,
    /// The hash of the picture.
    #[serde(default)]
    pub avatar: Option<String>,
    #[serde(default)]
    pub bot: bool,
}

#[derive(Deserialize)]
pub struct AttachedToMessage {
    pub id: String,
    pub filename: String,
    pub url: String,
    #[serde(default)]
    pub content_type: Option<String>,
    #[serde(default)]
    pub size: u64,
}

/// Where a reading of a channel starts.
#[derive(Clone, Copy)]
pub enum Page<'a> {
    Latest,
    Before(&'a str),
    After(&'a str),
}

/// The message, `None` when it is gone or hidden from the bot.
pub async fn read(channel_id: &str, message_id: &str) -> Result<Option<Posted>, DiscordError> {
    match as_bot(&path_of(channel_id, message_id)?).await {
        Ok(posted) => Ok(Some(posted)),
        Err(DiscordError::Refused(403 | 404)) => Ok(None),
        Err(error) => Err(error),
    }
}

/// Whether the message is still in the channel.
pub async fn is_there(channel_id: &str, message_id: &str) -> Result<bool, DiscordError> {
    let asked = match path_of(channel_id, message_id) {
        Ok(path) => as_bot::<IgnoredAny>(&path).await.map(|_| ()),
        Err(error) => Err(error),
    };
    match asked {
        Ok(()) => Ok(true),
        Err(DiscordError::Refused(404)) => Ok(false),
        Err(error) => Err(error),
    }
}

/// Up to `most` messages of the channel, the newest first; Discord gives a
/// hundred at a time.
pub async fn history(
    channel_id: &str,
    most: u8,
    page: Page<'_>,
) -> Result<Vec<Posted>, DiscordError> {
    let start = match page {
        Page::Latest => String::new(),
        Page::Before(id) => format!("&before={}", checked_id(id)?),
        Page::After(id) => format!("&after={}", checked_id(id)?),
    };
    let most = most.clamp(1, 100);
    let path = format!("{}?limit={most}{start}", messages_of(channel_id)?);
    as_bot(&path).await
}

/// Removes a message; one already gone is no failure.
pub async fn remove(channel_id: &str, message_id: &str, reason: &str) -> Result<(), DiscordError> {
    match remove_at(&path_of(channel_id, message_id)?, reason).await {
        Ok(()) | Err(DiscordError::Refused(404)) => Ok(()),
        Err(error) => Err(error),
    }
}

/// Removes several messages at once: a hundred at the most, none older than two weeks.
pub async fn remove_many(channel_id: &str, message_ids: &[&str]) -> Result<(), DiscordError> {
    #[derive(Serialize)]
    struct Removed<'a> {
        messages: &'a [&'a str],
    }

    // Discord refuses a list of one.
    if let [message_id] = message_ids {
        return remove(channel_id, message_id, "").await;
    }
    let path = format!("{}/bulk-delete", messages_of(channel_id)?);
    let removed = Removed {
        messages: message_ids,
    };
    change(Method::POST, &path, &removed, "").await?;
    Ok(())
}

/// The messages pinned in the channel, fifty at the most.
pub async fn pinned(channel_id: &str) -> Result<Vec<Posted>, DiscordError> {
    #[derive(Deserialize)]
    struct Pins {
        items: Vec<Pin>,
    }

    #[derive(Deserialize)]
    struct Pin {
        message: Posted,
    }

    let path = format!("{}/pins?limit=50", messages_of(channel_id)?);
    let pins: Pins = as_bot(&path).await?;
    Ok(pins.items.into_iter().map(|pin| pin.message).collect())
}

pub async fn pin(channel_id: &str, message_id: &str, reason: &str) -> Result<(), DiscordError> {
    Ok(change_at(Method::PUT, &pin_of(channel_id, message_id)?, reason).await?)
}

pub async fn unpin(channel_id: &str, message_id: &str, reason: &str) -> Result<(), DiscordError> {
    remove_at(&pin_of(channel_id, message_id)?, reason).await
}

fn pin_of(channel_id: &str, message_id: &str) -> Result<String, DiscordError> {
    let message_id = checked_id(message_id)?;
    Ok(format!("{}/pins/{message_id}", messages_of(channel_id)?))
}
