//! What Discord says the main bot is doing, as `admin/BotStatusCard.svelte`. The bot
//! keeps it and shows it.
use runique::prelude::*;

use administration_frame::visit::Visit;
use tools::{forms::form_choices::SelectOption, writing::translated_texts::text};

/// Where it is read, then written by the form.
const API: &str = "/api/admin/bot-status";

pub const TEXTS: &[&str] = &[
    "admin_botstatus_add",
    "admin_botstatus_desc",
    "admin_botstatus_empty",
    "admin_botstatus_interval",
    "admin_botstatus_presence",
    "admin_botstatus_remove",
    "admin_botstatus_save",
    "admin_botstatus_saved",
    "admin_botstatus_text",
    "admin_botstatus_title",
    "admin_botstatus_type",
    "admin_botstatus_url",
    "admin_botstatus_variables",
    "d7_loading_error",
];

const PRESENCES: [(&str, &str); 4] = [
    ("ONLINE", "admin_botstatus_online"),
    ("IDLE", "admin_botstatus_idle"),
    ("DND", "admin_botstatus_dnd"),
    ("INVISIBLE", "admin_botstatus_invisible"),
];

const KINDS: [(&str, &str); 6] = [
    ("CUSTOM", "admin_botstatus_custom"),
    ("PLAYING", "admin_botstatus_playing"),
    ("WATCHING", "admin_botstatus_watching"),
    ("LISTENING", "admin_botstatus_listening"),
    ("COMPETING", "admin_botstatus_competing"),
    ("STREAMING", "admin_botstatus_streaming"),
];

/// As the bot answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Saved {
    status: String,
    interval_seconds: i64,
    entries: Vec<Entry>,
}

#[derive(Deserialize, Serialize)]
struct Entry {
    #[serde(rename(deserialize = "type"))]
    kind: String,
    text: String,
    /// Of a stream only.
    #[serde(default)]
    url: String,
}

/// What `components/admin/bot_status.html` shows.
#[derive(Default, Serialize)]
pub struct BotStatus {
    api: &'static str,
    presences: Vec<SelectOption>,
    kinds: Vec<Kind>,
    interval: i64,
    entries: Vec<Entry>,
    /// Why it can't be read.
    error: Option<String>,
}

#[derive(Serialize)]
struct Kind {
    value: &'static str,
    label: String,
}

impl BotStatus {
    pub async fn read(visit: &Visit) -> Self {
        let saved = match visit.ask_bot_or_say::<Saved>(API).await {
            Ok(saved) => saved,
            Err(why) => {
                return Self {
                    error: Some(why),
                    ..Self::default()
                };
            }
        };
        Self {
            api: API,
            presences: PRESENCES
                .iter()
                .map(|(value, name)| SelectOption::of(value, name, *value == saved.status))
                .collect(),
            kinds: KINDS
                .iter()
                .map(|(value, name)| Kind {
                    value,
                    label: text(name),
                })
                .collect(),
            interval: saved.interval_seconds,
            entries: saved.entries,
            error: None,
        }
    }
}
