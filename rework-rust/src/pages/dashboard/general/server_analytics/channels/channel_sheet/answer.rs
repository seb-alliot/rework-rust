//! What the bot says of a channel: `/analytics/channels/{id}`.
use runique::prelude::serde_json::Value;
use runique::prelude::*;

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Answer {
    /// `None` once the channel is deleted: what it was stays known.
    pub channel: Option<Channel>,
    pub gone: Option<Gone>,
    pub activity: Activity,
    pub contributors: Contributors,
    pub heatmap: Heatmap,
    pub health: Health,
    pub moderation: Moderation,
    pub content: Content,
    pub audit_trail: Vec<Change>,
}

impl Answer {
    /// Its name, the last one it had once deleted.
    pub fn name(&self) -> Option<&str> {
        match (&self.channel, &self.gone) {
            (Some(channel), _) => Some(&channel.name),
            (None, Some(gone)) => gone.name.as_deref(),
            (None, None) => None,
        }
    }
}

/// What is left of a deleted channel.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Gone {
    pub name: Option<String>,
    pub category_name: Option<String>,
    pub created_at: Option<DateTime<Utc>>,
    pub transcripts: Vec<KeptTranscript>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct KeptTranscript {
    pub id: String,
    pub created_at: Option<DateTime<Utc>>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Channel {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub topic: Option<String>,
    pub nsfw: bool,
    pub rate_limit_per_user: Option<i64>,
    pub position: Option<i64>,
    pub created_at: Option<DateTime<Utc>>,
    pub category_name: Option<String>,
    pub bitrate: Option<f64>,
    pub user_limit: Option<i64>,
    pub is_private: bool,
    pub role_overwrites: Vec<Overwrite>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Overwrite {
    pub name: String,
    pub color: Option<String>,
    pub allow: i64,
    pub deny: i64,
    pub is_everyone: bool,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Activity {
    pub daily: Vec<Day>,
    pub previous_daily: Vec<Day>,
    pub totals: Totals,
    pub share: Share,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Day {
    pub date_key: String,
    pub messages: f64,
    pub unique_authors: f64,
    pub voice_minutes: f64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Totals {
    pub active_days: i64,
    pub unique_authors_avg: f64,
    pub avg_messages_per_day: f64,
    pub voice_minutes: f64,
    pub peak_date_key: Option<String>,
    pub peak_messages: f64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Share {
    pub messages_pct: f64,
    pub voice_pct: f64,
    pub rank: Option<i64>,
    pub channel_count: i64,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Contributors {
    /// The messages are recorded.
    pub available: bool,
    pub total: f64,
    pub items: Vec<Contributor>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Contributor {
    pub user_id: String,
    pub user_tag: Option<String>,
    pub avatar_url: Option<String>,
    pub messages: f64,
    pub share_pct: f64,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Heatmap {
    pub available: bool,
    /// A row a day, Monday first.
    pub matrix: Vec<Vec<f64>>,
    pub peak: Option<Peak>,
}

#[derive(Deserialize)]
pub struct Peak {
    pub day: usize,
    pub hour: usize,
    pub count: f64,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Health {
    pub configured: bool,
    pub excluded: bool,
    pub status: String,
    pub metrics: Pace,
    pub alerts: Vec<Alert>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Pace {
    pub avg_msg_per_day: f64,
    pub avg_msg_per_hour: f64,
    pub unique_authors_avg: f64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Alert {
    #[serde(rename = "type")]
    pub kind: String,
    pub status: String,
    pub confidence: f64,
    pub reason: Option<String>,
    pub created_at: Option<DateTime<Utc>>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Moderation {
    pub available: bool,
    pub deleted: f64,
    pub edited: f64,
    pub top_deleted: Vec<Deleter>,
    pub recent_deleted: Vec<Message>,
}

/// Whose messages were deleted, and how many.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Deleter {
    pub user_id: String,
    pub user_tag: Option<String>,
    pub count: f64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Message {
    pub message_id: String,
    pub author_id: String,
    pub author_name: Option<String>,
    pub author_avatar: Option<String>,
    pub is_bot: bool,
    pub content: Option<String>,
    pub created_at: Option<DateTime<Utc>>,
    pub edited_at: Option<String>,
    pub deleted_at: Option<DateTime<Utc>>,
    pub has_attachment: bool,
    pub embed_count: i64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Content {
    pub logging: Logging,
    pub recent_messages: Vec<Message>,
    pub counters: Counters,
    pub pinned: Vec<Pinned>,
    pub threads: Vec<Thread>,
    pub links: Vec<Link>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Logging {
    pub available: bool,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Counters {
    pub attachments: f64,
    pub bot_messages: f64,
    pub replies: f64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Pinned {
    pub author_name: String,
    pub content: String,
    pub created_at: Option<DateTime<Utc>>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Thread {
    pub name: String,
    pub archived: bool,
    pub locked: bool,
    pub message_count: Option<i64>,
    pub member_count: Option<i64>,
}

/// A channel of another server it is linked with.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Link {
    pub enabled: bool,
    pub direction: String,
    pub other_guild_id: String,
    pub other_channel_id: String,
    pub other_guild_name: Option<String>,
    pub other_channel_name: Option<String>,
}

/// A change of the channel itself, as the audit log tells it.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Change {
    pub event_type: String,
    pub created_at: Option<DateTime<Utc>>,
    pub executor_name: Option<String>,
    changed_fields: Value,
}

impl Change {
    pub fn fields(&self) -> String {
        let fields = self.changed_fields.as_array().into_iter().flatten();
        fields
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(", ")
    }
}
