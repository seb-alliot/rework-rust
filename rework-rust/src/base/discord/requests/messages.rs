//! What the bot says in a channel.
use reqwest::Method;
use runique::{
    prelude::{
        Serialize,
        serde_json::{self, Value},
    },
    serde::{Serializer, de::IgnoredAny},
};

use super::api::{as_bot, change};
use crate::DiscordError;

/// An embed as Discord's API writes one, without what is empty.
#[derive(Serialize)]
pub struct Embed {
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub color: u32,
    /// Name, value, and whether it sits beside the others.
    #[serde(skip_serializing_if = "Vec::is_empty", serialize_with = "named_fields")]
    pub fields: Vec<(String, String, bool)>,
    #[serde(skip_serializing_if = "Option::is_none", serialize_with = "footer")]
    pub footer: Option<String>,
    /// In ISO 8601.
    pub timestamp: String,
}

impl Embed {
    pub fn written(&self) -> Value {
        serde_json::to_value(self).expect("an embed holds texts and numbers only")
    }
}

fn named_fields<S: Serializer>(
    fields: &[(String, String, bool)],
    out: S,
) -> Result<S::Ok, S::Error> {
    #[derive(Serialize)]
    struct Field<'a> {
        name: &'a str,
        value: &'a str,
        inline: bool,
    }

    out.collect_seq(fields.iter().map(|(name, value, inline)| Field {
        name,
        value,
        inline: *inline,
    }))
}

fn footer<S: Serializer>(text: &Option<String>, out: S) -> Result<S::Ok, S::Error> {
    #[derive(Serialize)]
    struct Footer<'a> {
        text: &'a Option<String>,
    }

    Footer { text }.serialize(out)
}

/// Posts `message` (`content`, `embeds`, `components`, `allowed_mentions`…) in
/// a channel, at Discord's pace.
pub async fn send<M: Serialize + ?Sized>(
    channel_id: &str,
    message: &M,
) -> Result<(), DiscordError> {
    let path = format!("/channels/{channel_id}/messages");
    change(Method::POST, &path, message, "").await?;
    Ok(())
}

/// Whether the message is still in the channel.
pub async fn is_there(channel_id: &str, message_id: &str) -> Result<bool, DiscordError> {
    let path = format!("/channels/{channel_id}/messages/{message_id}");
    match as_bot::<IgnoredAny>(&path).await {
        Ok(_) => Ok(true),
        Err(DiscordError::Refused(404)) => Ok(false),
        Err(error) => Err(error),
    }
}
