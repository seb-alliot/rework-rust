//! What the bot answers of the two modules that analyse what is posted.
use runique::prelude::*;

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Supervision {
    pub aegis: Aegis,
    pub vision: Vision,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Aegis {
    pub queue: Queue,
    pub enabled_guilds: i64,
    pub analyzed: f64,
    pub toxic: f64,
    pub severe: i64,
    /// Analysed after it was too late to act.
    pub late: i64,
    pub pending_reviews: i64,
    pub series: Vec<Day>,
    pub emotions: HashMap<String, f64>,
    pub kinds: HashMap<String, f64>,
    pub status: HashMap<String, f64>,
    pub actions: HashMap<String, f64>,
    pub guilds: Vec<Server>,
}

/// The messages on their way to be analysed.
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Queue {
    /// `redis`, `memory` or `stopped`.
    pub backend: String,
    pub depth: i64,
    pub active: i64,
    pub concurrency: i64,
    pub processed: f64,
    pub failed: f64,
    pub dropped: i64,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Day {
    pub date_key: String,
    pub analyzed: f64,
    pub toxic: f64,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Server {
    pub guild_id: String,
    pub name: Option<String>,
    pub analyzed: f64,
    pub toxic: f64,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Vision {
    pub enabled_lists: i64,
    pub guilds_with_lists: i64,
    pub images: f64,
    pub global_images: f64,
    pub new_images: i64,
    pub image_sources: HashMap<String, f64>,
    pub domains: f64,
    pub global_domains: f64,
    pub text_samples: f64,
    pub reviews: HashMap<String, i64>,
    pub top_domains: Vec<Domain>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Domain {
    pub domain: String,
    pub hits: f64,
    pub source: String,
    pub global: bool,
    pub last_seen_at: DateTime<Utc>,
}

/// The images already known as scams.
#[derive(Deserialize)]
pub struct Images {
    pub images: Vec<Image>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Image {
    pub guild_name: Option<String>,
    pub filename: Option<String>,
    pub thumb: Option<String>,
    pub source: String,
    /// `BLOCKED` or `ALLOWED`.
    pub status: String,
    pub hits: i64,
}

/// The servers whose messages may train AegisAI, and how far each is.
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Training {
    /// AegisAI has its key.
    pub configured: bool,
    pub guilds: Vec<Trained>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Trained {
    pub guild_id: String,
    pub name: Option<String>,
    pub consent_at: Option<DateTime<Utc>>,
    pub status: String,
    pub completed_at: Option<DateTime<Utc>>,
    pub error: Option<String>,
    pub channels_done: i64,
    pub channels_total: i64,
    pub channels_skipped: i64,
    pub current_channel: Option<String>,
    pub scanned: f64,
    pub queued: f64,
}
