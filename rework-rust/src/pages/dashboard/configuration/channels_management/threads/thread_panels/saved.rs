//! The panels, as the bot keeps them.
use runique::prelude::{
    serde_json::{Map, Value, from_value, json},
    *,
};

use crate::threads::thread_drafts::with_settings;
use guild_channels::threads::thread_drafts::Draft;
use pages_core::dashboard::shared::{forms::form_choices::Choice, writing::translated_texts::text};

/// `/auto-thread/panels`, as the bot answers it.
#[derive(Deserialize)]
pub(super) struct Answer {
    pub(super) panels: Vec<Panel>,
    pub(super) forums: Vec<Forum>,
}

#[derive(Deserialize)]
pub(super) struct Forum {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) tags: Vec<Tag>,
}

#[derive(Deserialize)]
pub(super) struct Tag {
    pub(super) id: String,
    pub(super) name: String,
    emoji: Option<String>,
}

/// Read as the bot writes them; the template takes them by their Rust names.
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all(deserialize = "camelCase"))]
pub(super) struct Panel {
    pub(super) id: Option<String>,
    /// Not saved yet: `id` is the one of its draft.
    #[serde(skip_deserializing)]
    pub(super) is_draft: bool,
    pub(super) channel_id: Option<String>,
    pub(super) name: String,
    pub(super) enabled: bool,
    title: String,
    description: String,
    color: String,
    image_url: Option<String>,
    pub(super) log_channel_id: Option<String>,
    pub(super) buttons: Vec<Button>,
    /// `None` until it is published.
    pub(super) message_id: Option<String>,
    #[serde(default)]
    pub(super) stats: Stats,
}

impl Panel {
    pub(super) fn drafted(draft: Draft) -> Option<Self> {
        let usual = Map::from_iter([
            ("name".to_string(), json!("")),
            ("enabled".to_string(), json!(true)),
            ("title".to_string(), json!("")),
            ("description".to_string(), json!("")),
            ("color".to_string(), json!("#5865f2")),
            ("buttons".to_string(), json!([])),
        ]);
        let panel: Self = with_settings(usual, &draft)?;
        Some(Self {
            id: Some(draft.id),
            is_draft: true,
            buttons: draft.rows.into_iter().map(Button::drafted).collect(),
            ..panel
        })
    }
}

#[derive(Clone, Default, Deserialize, Serialize)]
pub(super) struct Stats {
    pub(super) total: i64,
    pub(super) open: i64,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(default, rename_all(deserialize = "camelCase"))]
pub(super) struct Button {
    pub(super) id: String,
    label: String,
    emoji: Option<String>,
    pub(super) style: String,
    pub(super) target: String,
    pub(super) target_channel_id: Option<String>,
    title_label: String,
    title_placeholder: String,
    pub(super) fields: Vec<Question>,
    name_template: String,
    starter_message: String,
    pub(super) archive_minutes: i64,
    pub(super) slowmode_seconds: i64,
    max_open_per_member: i64,
    pub(super) cooldown_seconds: i64,
    pub(super) allowed_role_ids: Vec<String>,
    pub(super) mention_role_ids: Vec<String>,
    pub(super) forum_tag_ids: Vec<String>,
    pub(super) forum_choice_tag_ids: Vec<String>,
    pub(super) resolved_tag_id: Option<String>,
    join_requests: bool,
    claim_after_days: i64,
}

/// `defaultThreadPanelButton`.
impl Default for Button {
    fn default() -> Self {
        Self {
            id: String::new(),
            label: text("tp_default_button"),
            emoji: None,
            style: "primary".to_string(),
            target: "public".to_string(),
            target_channel_id: None,
            title_label: text("tp_default_title_label"),
            title_placeholder: String::new(),
            fields: Vec::new(),
            name_template: "{title}".to_string(),
            starter_message: String::new(),
            archive_minutes: 1440,
            slowmode_seconds: 0,
            max_open_per_member: 0,
            cooldown_seconds: 0,
            allowed_role_ids: Vec::new(),
            mention_role_ids: Vec::new(),
            forum_tag_ids: Vec::new(),
            forum_choice_tag_ids: Vec::new(),
            resolved_tag_id: None,
            join_requests: false,
            claim_after_days: 0,
        }
    }
}

impl Button {
    /// One that may still be written.
    pub(super) fn drafted(row: Value) -> Self {
        let id = row["id"].as_str().unwrap_or_default().to_string();
        let button: Self = from_value(row).unwrap_or_default();
        Self { id, ..button }
    }
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(default, rename_all(deserialize = "camelCase"))]
pub(super) struct Question {
    pub(super) id: String,
    label: String,
    placeholder: String,
    pub(super) style: String,
    required: bool,
    max_length: i64,
}

impl Default for Question {
    fn default() -> Self {
        Self {
            id: String::new(),
            label: String::new(),
            placeholder: String::new(),
            style: "paragraph".to_string(),
            required: false,
            max_length: 1000,
        }
    }
}

impl Tag {
    pub(super) fn choice(&self) -> Choice {
        Choice {
            id: self.id.clone(),
            name: match &self.emoji {
                Some(emoji) => format!("{emoji} {}", self.name),
                None => self.name.clone(),
            },
        }
    }
}
