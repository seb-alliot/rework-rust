//! What the bot and our own routes answer about the announcements.
use runique::prelude::{serde_json::Value, *};

/// What the editor takes back from one already sent, or from a template.
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Draft {
    pub title: Option<String>,
    pub message: String,
    pub color: String,
    pub thumbnail_url: Option<String>,
    pub image_url: Option<String>,
    pub footer_text: Option<String>,
    /// `{ en: { title, message, footerText } }`, read by the script.
    pub translations: Option<Value>,
    #[serde(default)]
    pub poll_options: Vec<String>,
    #[serde(default)]
    pub feedback_label: Option<String>,
}

#[derive(Deserialize)]
pub struct Logs {
    pub logs: Vec<Log>,
}

/// An announcement of the history.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Log {
    pub id: String,
    pub username: Option<String>,
    #[serde(flatten)]
    pub draft: Draft,
    pub success_count: i64,
    pub fail_count: i64,
    pub total_targeted: i64,
    pub status: String,
    pub scheduled_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Deserialize)]
pub struct SavedTemplates {
    pub templates: Vec<SavedTemplate>,
}

#[derive(Deserialize)]
pub struct SavedTemplate {
    pub id: String,
    pub name: String,
    #[serde(flatten)]
    pub draft: Draft,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Media {
    pub media: Vec<Hosted>,
    pub used_bytes: i64,
    pub quota_bytes: i64,
}

/// A picture Kotbo hosts.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Hosted {
    pub id: String,
    pub file_name: String,
    pub size: i64,
    pub url: String,
    pub usage_count: i64,
}

#[derive(Default, Deserialize)]
pub struct Emojis {
    pub emojis: Vec<BotEmoji>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BotEmoji {
    pub key: String,
    pub discord_name: String,
    /// `<:name:id>` when Discord has it.
    pub formatted: String,
    pub unicode: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Servers {
    pub guilds: Vec<Server>,
    pub source_channel: Option<Source>,
    pub source_channel_en: Option<Source>,
}

/// The channel an announcement is published in, which Discord passes on.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    pub guild_id: String,
    pub channel_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Server {
    pub id: String,
    pub name: String,
    pub icon: Option<String>,
    pub broadcast_channel_id: Option<String>,
    /// `OK`, `MISSING` or `UNSET`.
    pub channel_status: String,
    pub channels: Vec<Channel>,
}

impl Server {
    /// The name of the channel it gets the announcements in.
    pub fn chosen_channel(&self) -> Option<&str> {
        let chosen = self.broadcast_channel_id.as_deref()?;
        let channel = self.channels.iter().find(|channel| channel.id == chosen)?;
        Some(&channel.name)
    }
}

#[derive(Deserialize)]
pub struct Channel {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub kind: Option<i64>,
    pub category: Option<String>,
}

#[derive(Deserialize)]
pub struct Deliveries {
    pub deliveries: Vec<Delivery>,
}

/// What became of an announcement on a server.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Delivery {
    pub guild_id: String,
    pub guild_name: String,
    pub channel_name: Option<String>,
    pub status: String,
    pub reason: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PollResults {
    pub options: Vec<PollOption>,
    pub total: i64,
    pub closes_at: Option<DateTime<Utc>>,
    pub by_guild: Vec<Turnout>,
}

#[derive(Deserialize)]
pub struct PollOption {
    pub label: String,
    pub votes: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Turnout {
    pub guild_name: String,
    pub votes: i64,
}

#[derive(Deserialize)]
pub struct Feedbacks {
    pub feedbacks: Vec<Feedback>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Feedback {
    pub guild_name: String,
    pub content: String,
    pub created_at: DateTime<Utc>,
}
