//! What the bot answers about the tags.
use std::collections::HashMap;

use runique::{
    chrono::{DateTime, Utc},
    prelude::*,
};

use crate::wizard::Target;
use page_settings_cards::Config;

/// `/tag-automod/search`.
#[derive(Default, Deserialize)]
pub(super) struct FoundServers {
    pub(super) servers: Vec<Target>,
}

/// `/tag-automod`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Answer {
    #[serde(default)]
    pub(super) config: Config,
    #[serde(default)]
    pub(super) configured: bool,
    #[serde(default)]
    pub(super) rules: Vec<Rule>,
    #[serde(default)]
    pub(super) max_rules: usize,
    pub(super) own_tag: Option<String>,
    pub(super) own_badge_url: Option<String>,
    #[serde(default)]
    pub(super) jail_configured: bool,
    #[serde(default)]
    pub(super) fleet_min_reporters: u32,
    #[serde(default)]
    pub(super) stats: Stats,
    #[serde(default)]
    pub(super) waves: Vec<Wave>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub(super) struct Stats {
    #[serde(default)]
    pub(super) members_with_other_tag: u64,
    #[serde(default)]
    pub(super) events7d: u64,
    #[serde(default)]
    pub(super) by_status: HashMap<String, u64>,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Rule {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub enabled: bool,
    pub effect: String,
    pub target_type: String,
    pub target_guild_id: Option<String>,
    pub target_name: Option<String>,
    pub target_icon: Option<String>,
    pub pattern: Option<String>,
    pub match_mode: String,
    pub action: String,
    pub duration_min: Option<i64>,
    pub role_id: Option<String>,
    pub message: Option<String>,
    pub escalate_after_min: Option<i64>,
    pub escalate_action: Option<String>,
    pub escalate_duration_min: Option<i64>,
    pub expires_at: Option<DateTime<Utc>>,
    pub source: String,
    #[serde(default)]
    pub fleet_blocks: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Wave {
    pub(super) id: String,
    pub(super) tag: Option<String>,
    #[serde(default)]
    pub(super) user_ids: Vec<String>,
    pub(super) kind: String,
    pub(super) status: String,
    pub(super) created_at: DateTime<Utc>,
}

/// `/tag-automod/events`.
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub(super) struct Events {
    #[serde(default)]
    pub(super) events: Vec<Event>,
    #[serde(default)]
    pub(super) has_more: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Event {
    pub(super) id: String,
    pub(super) user_id: String,
    pub(super) user_tag: Option<String>,
    pub(super) tag: Option<String>,
    pub(super) trigger: String,
    pub(super) action: String,
    pub(super) status: String,
    pub(super) due_at: Option<DateTime<Utc>>,
    pub(super) escalate_action: Option<String>,
    pub(super) created_at: DateTime<Utc>,
}
