//! What the bot says in a channel.
use reqwest::Method;
use runique::prelude::serde_json::{Value, json};

use super::api::{as_bot, change};
use crate::discord::DiscordError;

/// An embed as Discord's API writes one, without what is empty.
pub struct Embed {
    pub title: String,
    pub description: Option<String>,
    pub color: u32,
    /// Name, value, and whether it sits beside the others.
    pub fields: Vec<(String, String, bool)>,
    pub footer: Option<String>,
    /// In ISO 8601.
    pub timestamp: String,
}

impl Embed {
    pub fn written(&self) -> Value {
        let mut embed = json!({
            "title": self.title,
            "color": self.color,
            "timestamp": self.timestamp,
        });
        if let Some(description) = &self.description {
            embed["description"] = json!(description);
        }
        if !self.fields.is_empty() {
            let fields: Vec<Value> = self
                .fields
                .iter()
                .map(|(name, value, inline)| json!({ "name": name, "value": value, "inline": inline }))
                .collect();
            embed["fields"] = json!(fields);
        }
        if let Some(footer) = &self.footer {
            embed["footer"] = json!({ "text": footer });
        }
        embed
    }
}

/// Posts `message` (`content`, `embeds`, `components`, `allowed_mentions`…) in
/// a channel, at Discord's pace.
pub async fn send(channel_id: &str, message: &Value) -> Result<(), DiscordError> {
    let path = format!("/channels/{channel_id}/messages");
    change(Method::POST, &path, message, "").await?;
    Ok(())
}

/// Whether the message is still in the channel.
pub async fn is_there(channel_id: &str, message_id: &str) -> Result<bool, DiscordError> {
    let path = format!("/channels/{channel_id}/messages/{message_id}");
    match as_bot::<Value>(&path).await {
        Ok(_) => Ok(true),
        Err(DiscordError::Refused(404)) => Ok(false),
        Err(error) => Err(error),
    }
}
