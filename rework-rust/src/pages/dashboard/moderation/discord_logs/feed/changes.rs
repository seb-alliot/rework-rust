//! What a change of the server says: a value before and after, or a text line by line.
use runique::prelude::{serde_json::Value, *};

use crate::text_comparison::{ChangedLine, changed_lines};
use tools::writing::translated_texts::text;

/// Whose value is a text, shown line by line.
const CONTENT: &str = "content";

/// One of the things changed.
pub struct Change {
    pub key: String,
    pub values: ChangedValues,
}

pub enum ChangedValues {
    Lines(Vec<ChangedLine>),
    BeforeAfter(String, String),
}

/// A change, as the bot keeps it.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct KeptChange {
    field: String,
    pub label: String,
    before: Value,
    after: Value,
    added: Vec<String>,
    removed: Vec<String>,
    reset: Vec<String>,
}

impl Change {
    pub fn of(kept: KeptChange) -> Self {
        let values = if kept.field == CONTENT {
            let content = |value: &Value| value.as_str().unwrap_or_default().to_string();
            ChangedValues::Lines(changed_lines(&content(&kept.before), &content(&kept.after)))
        } else if kept.added.is_empty() && kept.removed.is_empty() && kept.reset.is_empty() {
            ChangedValues::BeforeAfter(value_name(&kept.before), value_name(&kept.after))
        } else {
            let signed = |sign: char, items: &[String]| -> Vec<String> {
                items.iter().map(|item| format!("{sign} {item}")).collect()
            };
            let mut after = signed('+', &kept.added);
            after.extend(signed('±', &kept.reset));
            let listed = |items: Vec<String>| {
                if items.is_empty() {
                    "—".to_string()
                } else {
                    items.join(", ")
                }
            };
            ChangedValues::BeforeAfter(listed(signed('−', &kept.removed)), listed(after))
        };
        Self {
            key: kept.label,
            values,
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
