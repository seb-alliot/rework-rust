//! What `/confessions` answers.
use runique::prelude::*;

#[derive(Deserialize)]
pub(super) struct Answer {
    pub(super) config: Settings,
    pub(super) confessions: Vec<Confession>,
    pub(super) reveals: Vec<Reveal>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Settings {
    pub(super) channel_id: Option<String>,
    pub(super) log_channel_id: Option<String>,
    pub(super) cooldown_seconds: i64,
    pub(super) reply_cooldown_seconds: i64,
    pub(super) show_author: bool,
    pub(super) review_enabled: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Confession {
    pub(super) number: i64,
    pub(super) content: String,
    pub(super) created_at: DateTime<Utc>,
    pub(super) deleted_at: Option<DateTime<Utc>>,
    pub(super) status: String,
    pub(super) replies: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Reveal {
    pub(super) revealed_by: String,
    pub(super) revealed_by_name: String,
    pub(super) reason: Option<String>,
    pub(super) created_at: DateTime<Utc>,
    pub(super) number: i64,
    pub(super) is_reply: bool,
}
