//! The rules of the threads, as the bot keeps them.
use runique::prelude::{
    serde_json::{Map, Value, json},
    *,
};

use crate::threads::thread_drafts::with_settings;
use guild_channels::threads::thread_drafts::Draft;

/// `/auto-thread/configs`, as the bot answers it.
#[derive(Deserialize)]
pub(super) struct Answer {
    pub(super) configs: Vec<Config>,
}

/// Read as the bot writes them; the template takes them by their Rust names.
#[derive(Clone, Deserialize, Serialize)]
#[serde(default, rename_all(deserialize = "camelCase"))]
pub(super) struct Config {
    pub(super) id: Option<String>,
    /// Not saved yet: `id` is the one of its draft.
    #[serde(skip_deserializing)]
    pub(super) is_draft: bool,
    pub(super) channel_id: Option<String>,
    pub(super) name: String,
    pub(super) enabled: bool,
    trigger: String,
    pub(super) conditions: Value,
    pub(super) naming_mode: String,
    pub(super) naming_rules: Option<Vec<Value>>,
    pub(super) archive_minutes: i64,
    pub(super) rename_permission: String,
    allow_bots: bool,
    reject_action: String,
    /// Left empty in a draft, it stays so until all of it is saved.
    reject_delay_seconds: Value,
    reject_message: Option<String>,
    pub(super) position: i64,
    pub(super) thread_count: i64,
}

/// `defaultAutoThreadConfig`.
impl Default for Config {
    fn default() -> Self {
        Self {
            id: None,
            is_draft: false,
            channel_id: None,
            name: String::new(),
            enabled: true,
            trigger: "all".to_string(),
            conditions: Value::Null,
            naming_mode: "first_line".to_string(),
            naming_rules: None,
            archive_minutes: 1440,
            rename_permission: "moderators".to_string(),
            allow_bots: false,
            reject_action: "keep".to_string(),
            reject_delay_seconds: json!(60),
            reject_message: None,
            position: 0,
            thread_count: 0,
        }
    }
}

impl Config {
    pub(super) fn drafted(draft: Draft) -> Self {
        let config: Option<Self> = with_settings(Map::new(), &draft);
        Self {
            id: Some(draft.id),
            is_draft: true,
            naming_rules: Some(draft.rows),
            ..config.unwrap_or_default()
        }
    }
}

#[derive(Clone, Default, Deserialize, Serialize)]
pub(super) struct NamingRule {
    #[serde(rename(deserialize = "type"))]
    pub(super) kind: String,
    #[serde(default)]
    pub(super) value: Option<String>,
}
