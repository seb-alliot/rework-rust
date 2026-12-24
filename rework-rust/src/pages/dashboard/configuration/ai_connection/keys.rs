//! The keys, what each may do and what it did.
use chrono_tz::Tz;
use runique::prelude::{
    serde_json::{self, Value},
    *,
};

use super::{
    MadeLink,
    editor::{Permission, permission},
};
use pages_core::dashboard::shared::writing::translated_texts::{day_and_time, text, text_with};

/// The colours of `localInitialAvatar`, dark enough under white text.
const INITIAL_COLORS: [&str; 10] = [
    "#7c3aed", "#2563eb", "#0891b2", "#059669", "#ca8a04", "#ea580c", "#dc2626", "#db2777",
    "#4f46e5", "#475569",
];

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub(super) struct Key {
    pub(super) id: String,
    name: String,
    display_key: String,
    permissions: Vec<String>,
    last_used_at: Option<DateTime<Utc>>,
    owner_id: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Logs {
    pub(super) logs: Vec<LogEntry>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct LogEntry {
    pub(super) id: String,
    ts: Option<DateTime<Utc>>,
    level: String,
    event: String,
    method: String,
    pub(super) url: String,
    ua: String,
    data: Value,
}

#[derive(Serialize)]
pub(super) struct ShownKey {
    pub(super) id: String,
    name: String,
    display_key: String,
    is_orphan: bool,
    last_used: String,
    permissions: Vec<Permission>,
    delete_confirm: String,
    /// The direct link just asked for.
    link: Option<MadeLink>,
}

#[derive(Serialize)]
pub(super) struct ShownLog {
    pub(super) id: String,
    time: String,
    level: String,
    event: String,
    request: String,
    agent: String,
    data: String,
}

/// FNV-1a over the UTF-16 units, as `seedHash`: the same name, the same colour.
pub(super) fn color_of(name: &str) -> &'static str {
    let hash = name.encode_utf16().fold(0x811c_9dc5_u32, |hash, unit| {
        (hash ^ u32::from(unit)).wrapping_mul(0x0100_0193)
    });
    INITIAL_COLORS[hash as usize % INITIAL_COLORS.len()]
}

impl Key {
    pub(super) fn shown(self, link: Option<MadeLink>, zone: &Tz) -> ShownKey {
        let last_used = self
            .last_used_at
            .map_or_else(|| "-".to_string(), |date| day_and_time(&date, zone));
        ShownKey {
            is_orphan: self.owner_id.as_deref().is_none_or(str::is_empty),
            last_used: text_with("mcp_last_used", &[("date", &last_used)]),
            permissions: self
                .permissions
                .iter()
                .map(|each| permission(each))
                .collect(),
            delete_confirm: format!(
                "{}\n\n{}",
                text("mcp_delete_modal_title"),
                text_with("mcp_delete_modal_desc", &[("name", &self.name)])
            ),
            link,
            id: self.id,
            name: self.name,
            display_key: self.display_key,
        }
    }
}

impl LogEntry {
    pub(super) fn shown(self, zone: &Tz) -> ShownLog {
        ShownLog {
            time: self
                .ts
                .map(|ts| ts.with_timezone(zone).format("%H:%M:%S").to_string())
                .unwrap_or_default(),
            level: match self.level.as_str() {
                "error" | "warn" => self.level.clone(),
                _ => "info".into(),
            },
            request: format!("{} {}", self.method, self.url),
            agent: if self.ua.is_empty() {
                text("mcp_logs_no_ua")
            } else {
                self.ua
            },
            data: serde_json::to_string_pretty(&self.data).unwrap_or_default(),
            id: self.id,
            event: self.event,
        }
    }
}
