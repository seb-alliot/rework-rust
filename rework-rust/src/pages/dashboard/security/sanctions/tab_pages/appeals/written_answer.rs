//! What the member answered to a question of the appeal.
use runique::prelude::{serde_json::Value, *};

#[derive(Serialize)]
pub(super) struct Answer {
    label: String,
    value: String,
}

impl Answer {
    pub(super) fn line(&self) -> String {
        format!("{} : {}", self.label, self.value)
    }

    pub(super) fn of(key: &str, value: &Value) -> Self {
        Self {
            label: key.strip_prefix("appeal_").unwrap_or(key).replace('_', " "),
            value: match value {
                Value::Array(values) => values
                    .iter()
                    .map(answer_text)
                    .collect::<Vec<_>>()
                    .join(", "),
                other => answer_text(other),
            },
        }
    }
}

/// A value of an answer, as `String(value)` writes it.
fn answer_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}
