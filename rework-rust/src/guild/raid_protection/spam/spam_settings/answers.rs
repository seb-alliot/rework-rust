//! What this page answers, as sent in JSON.

use runique::prelude::Serialize;
use runique::prelude::serde_json::Value;

#[derive(Serialize)]
pub struct ShownSpamPage<'a> {
    pub config: Option<ShownSpamSettings<'a>>,
    pub stats: Value,
}

#[derive(Serialize)]
pub struct ListedHistogram {
    pub from: usize,
    pub to: usize,
    pub count: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownSpamSettings<'a> {
    pub guild_id: &'a str,
    pub enabled: bool,
    pub shadow_mode: bool,
    pub log_threshold: i32,
    pub delete_threshold: i32,
    pub timeout_threshold: i32,
    pub ban_threshold: i32,
    pub timeout_minutes: i32,
    pub alert_channel_id: Option<&'a str>,
    pub bypass_role_ids: &'a [String],
    pub bypass_channel_ids: &'a [String],
    pub typing_signal_enabled: bool,
    pub paste_signal_enabled: bool,
    pub cross_channel_enabled: bool,
    pub duplicate_enabled: bool,
    pub cadence_enabled: bool,
    pub content_enabled: bool,
    pub trust_enabled: bool,
    pub window_seconds: i32,
    pub cross_channel_threshold: i32,
    pub duplicate_similarity: f64,
    pub created_at: String,
    pub updated_at: String,
}
