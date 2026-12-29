//! What a copy keeps of a server, in the form the bot and the exported files know.
use std::collections::HashSet;

use runique::prelude::serde_json::Value;
use runique::prelude::{Deserialize, Serialize};

use super::kotbo_settings::KotboSettings;

/// The name Discord gives a channel hidden from the bot: the real one is unknown.
const HIDDEN_CHANNEL: &str = "___hidden___";

pub fn is_hidden_name(name: &str) -> bool {
    name == HIDDEN_CHANNEL
}

/// A copy read back may be old, or come from a file: what it lacks is empty.
#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
pub struct SavedServer {
    pub roles: Vec<SavedRole>,
    pub channels: Vec<SavedChannel>,
    pub members: Vec<SavedMember>,
    pub emojis: Vec<SavedEmoji>,
    pub stickers: Vec<SavedSticker>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub messages: Option<Vec<SavedMessage>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kotbo: Option<KotboSettings>,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SavedRole {
    pub id: String,
    pub name: String,
    pub color: u32,
    pub hoist: bool,
    /// Its rank from the lowest, which everybody has.
    pub position: i64,
    pub permissions: String,
    pub mentionable: bool,
    /// The hash of its picture.
    pub icon: Option<String>,
    pub unicode_emoji: Option<String>,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SavedChannel {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub kind: u8,
    pub parent_id: Option<String>,
    pub position: Option<i64>,
    pub topic: Option<String>,
    pub nsfw: Option<bool>,
    pub rate_limit_per_user: Option<u32>,
    pub bitrate: Option<u32>,
    pub user_limit: Option<u32>,
    pub permission_overwrites: Option<Vec<SavedRule>>,
}

impl SavedChannel {
    pub fn is_hidden(&self) -> bool {
        is_hidden_name(&self.name)
    }
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
pub struct SavedRule {
    pub id: String,
    #[serde(rename = "type")]
    pub about: About,
    pub allow: String,
    pub deny: String,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum About {
    #[default]
    Role,
    Member,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SavedMember {
    pub id: String,
    pub username: String,
    pub discriminator: String,
    pub display_name: Option<String>,
    pub avatar: Option<String>,
    pub roles: Vec<String>,
    pub joined_at: Option<String>,
    pub nick: Option<String>,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
pub struct SavedEmoji {
    pub id: String,
    pub name: String,
    pub animated: bool,
    pub available: Option<bool>,
    pub url: String,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
pub struct SavedSticker {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    /// A text, or a list of them.
    pub tags: Value,
    pub format: u8,
    pub url: String,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SavedMessage {
    pub id: String,
    pub channel_id: String,
    pub author_id: String,
    pub content: String,
    pub timestamp: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edited_timestamp: Option<String>,
    pub attachments: Vec<String>,
    pub embeds: Vec<Value>,
    pub reactions: Vec<Value>,
}

impl SavedServer {
    /// How many channels the bot couldn't see.
    pub fn hidden_channels(&self) -> usize {
        let hidden = self.channels.iter().filter(|channel| channel.is_hidden());
        hidden.count()
    }

    /// The channels the copy names by their identifier.
    pub fn channel_ids(&self) -> HashSet<String> {
        self.channels
            .iter()
            .map(|channel| channel.id.clone())
            .collect()
    }
}
