//! A change, with its state before and after.
use chrono_tz::Tz;
use runique::prelude::{serde_json::Value, *};

use super::asked::KINDS;
use crate::text_comparison::Comparison;
use pages_core::dashboard::shared::writing::translated_texts::{day, text};

/// `/audit-events`, as the bot answers it.
#[derive(Deserialize)]
pub(super) struct Found {
    pub(super) events: Vec<Event>,
    pub(super) total: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Event {
    event_type: String,
    target_id: String,
    target_name: Option<String>,
    executor_name: Option<String>,
    channel_name: Option<String>,
    #[serde(default)]
    changes: Vec<Change>,
    reason: Option<String>,
    created_at: DateTime<Utc>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Change {
    field: String,
    label: String,
    before: Value,
    after: Value,
    added: Vec<String>,
    removed: Vec<String>,
    reset: Vec<String>,
}

#[derive(Deserialize)]
pub(super) struct Executors {
    pub(super) executors: Vec<Executor>,
}

#[derive(Deserialize)]
pub(super) struct Executor {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) count: i64,
}

#[derive(Serialize)]
pub(super) struct EventRow {
    label: String,
    icon: &'static str,
    color: &'static str,
    target: String,
    date: String,
    pub(super) executor: String,
    channel: Option<String>,
    reason: Option<String>,
    changes: Vec<ChangeRow>,
}

/// One of the three: a text compared, what a list won and lost, or two values.
#[derive(Serialize)]
struct ChangeRow {
    label: String,
    comparison: Option<Comparison>,
    items: Vec<Item>,
    before: String,
    after: String,
}

#[derive(Serialize)]
struct Item {
    label: String,
    tone: &'static str,
}

impl EventRow {
    pub(super) fn of(event: Event, zone: &Tz) -> Self {
        let kind = KINDS.iter().find(|(kind, ..)| *kind == event.event_type);
        let (label, icon, color) = kind.map_or(
            (event.event_type, "git-compare", "var(--on-surface-variant)"),
            |(_, label, icon, color)| (text(label), *icon, *color),
        );
        let at = event.created_at;
        Self {
            label,
            icon,
            color,
            target: event.target_name.unwrap_or(event.target_id),
            date: format!(
                "{} {}",
                day(&at, zone),
                at.with_timezone(zone).format("%H:%M")
            ),
            executor: event
                .executor_name
                .unwrap_or_else(|| text("audit_unknown_executor")),
            channel: event.channel_name,
            reason: event.reason,
            changes: event.changes.into_iter().map(ChangeRow::of).collect(),
        }
    }
}

impl ChangeRow {
    pub(super) fn of(change: Change) -> Self {
        let mut items = Vec::new();
        for (sign, tone, list) in [
            ('+', "success", change.added),
            ('−', "danger", change.removed),
            ('±', "neutral", change.reset),
        ] {
            items.extend(list.into_iter().map(|item| Item {
                label: format!("{sign} {item}"),
                tone,
            }));
        }
        Self {
            // A message is compared; the other fields are a word or two.
            comparison: (change.field == "content").then(|| {
                Comparison::of(
                    change.before.as_str().unwrap_or_default(),
                    change.after.as_str().unwrap_or_default(),
                )
            }),
            before: value_name(&change.before),
            after: value_name(&change.after),
            label: change.label,
            items,
        }
    }
}

fn value_name(value: &Value) -> String {
    match value {
        Value::Bool(true) => text("common_yes"),
        Value::Bool(false) => text("common_no"),
        Value::String(value) if !value.is_empty() => value.clone(),
        Value::Null | Value::String(_) => text("audit_empty_value"),
        value => value.to_string(),
    }
}
