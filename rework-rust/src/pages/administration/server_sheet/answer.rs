//! What the bot answers of a server: `/api/admin/insights/guilds/{id}`.
use std::collections::BTreeMap;

use runique::prelude::*;

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Sheet {
    /// Whether the bot is still on the server.
    pub present: bool,
    pub guild: Guild,
    /// `None` for a server never recorded.
    pub access: Option<Access>,
    pub health: Health,
    pub totals: Totals,
    pub fleet: Fleet,
    pub series: Vec<Day>,
    /// Monday first, by hour, in UTC.
    pub heat: Option<Vec<Vec<f64>>>,
    pub channels: Vec<Channel>,
    pub categories: Vec<Category>,
    pub content: Option<Content>,
    pub modules: Vec<Module>,
    pub aegis: Aegis,
    pub vision: Vision,
    pub audit: Vec<Decision>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Guild {
    pub id: String,
    pub name: Option<String>,
    pub icon: Option<String>,
    pub banner: Option<String>,
    pub owner_id: Option<String>,
    pub created_at: Option<DateTime<Utc>>,
    pub joined_at: Option<DateTime<Utc>>,
    pub premium_tier: Option<i64>,
    pub boosts: Option<i64>,
    pub locale: Option<String>,
    pub roles_count: Option<i64>,
    pub emojis_count: Option<i64>,
    pub channels_count: Option<i64>,
    pub shard_id: Option<i64>,
    pub bot_is_admin: Option<bool>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Access {
    pub activated_at: Option<DateTime<Utc>>,
    pub activation_code: Option<String>,
    pub plan: String,
    pub access_type: String,
    pub access_expires_at: Option<DateTime<Utc>>,
    pub onboarding_completed_at: Option<DateTime<Utc>>,
    pub stripe_subscription_status: Option<String>,
    pub stripe_cancel_at_period_end: bool,
    pub stripe_current_period_end: Option<DateTime<Utc>>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Health {
    /// Out of 100.
    pub score: i64,
    pub signals: Vec<Signal>,
}

/// Why the server has that score, in the words of the bot.
#[derive(Deserialize)]
pub struct Signal {
    /// `danger`, `warning`, `info` or `success`.
    pub tone: String,
    pub label: String,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Totals {
    pub messages: f64,
    pub voice_minutes: f64,
    pub joined: i64,
    pub left: i64,
    pub sanctions: i64,
    pub warns: i64,
    pub timeouts: i64,
    pub kicks: i64,
    pub bans: i64,
    pub active_members_avg: f64,
    pub member_count: i64,
}

/// Its place among every server.
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Fleet {
    pub rank: Option<i64>,
    pub of: i64,
    pub median: f64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Day {
    pub date_key: String,
    pub messages: f64,
    pub voice_minutes: f64,
    pub active_members: f64,
    pub joined: f64,
    pub left: f64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Channel {
    pub name: Option<String>,
    pub category_name: Option<String>,
    pub messages: f64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Category {
    pub name: Option<String>,
    pub messages: f64,
    pub voice_minutes: f64,
    pub channels: i64,
}

/// What the messages are made of.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Content {
    pub messages: f64,
    pub with_link: f64,
    pub with_emoji: f64,
    pub type_text: f64,
    pub type_image: f64,
    pub type_gif: f64,
    pub type_video: f64,
    pub type_sticker: f64,
    pub type_file: f64,
    pub type_voice: f64,
    pub type_poll: f64,
    pub style_reply: f64,
    pub style_mention: f64,
    pub style_thread: f64,
    pub len_long: f64,
    pub len_short: f64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Module {
    pub name: String,
    pub enabled: bool,
    pub activated_at: Option<DateTime<Utc>>,
    pub last_used_at: Option<DateTime<Utc>>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Aegis {
    pub enabled: bool,
    pub review_threshold: Option<f64>,
    pub auto_threshold: Option<f64>,
    pub analyzed: f64,
    pub toxic: f64,
    pub severe: f64,
    /// How many of each kind.
    pub detections: BTreeMap<String, i64>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Vision {
    pub lists: i64,
    pub images: i64,
    /// How many are at each status.
    pub reviews: BTreeMap<String, i64>,
}

/// What an administrator of the bot did to the server.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Decision {
    pub action: String,
    pub summary: String,
    pub outcome: String,
    pub actor_name: Option<String>,
    pub actor_id: String,
    pub created_at: DateTime<Utc>,
}
