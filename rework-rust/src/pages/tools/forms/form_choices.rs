//! What the member picks from in the forms.
use runique::prelude::serde_json::Value;
use runique::prelude::*;

use crate::writing::translated_texts::text;

/// As `forms/searchable_select.html` and `forms/multi_select.html` take it.
#[derive(Clone, Deserialize, Serialize)]
pub struct Choice {
    pub id: String,
    pub name: String,
}

/// `choices`, with the saved ones they lack: a form would otherwise erase them
/// when it is saved, after Discord didn't answer for instance.
pub fn with_missing_choices(
    choices: Vec<Choice>,
    saved: &[&Option<String>],
    gone: &str,
) -> Vec<Choice> {
    let saved = saved.iter().filter_map(|id| id.as_deref());
    with_missing_ids(choices, saved, gone)
}

/// The same for ids that are always known.
pub fn with_missing_ids<'a>(
    mut choices: Vec<Choice>,
    saved: impl Iterator<Item = &'a str>,
    gone: &str,
) -> Vec<Choice> {
    for id in saved {
        if !choices.iter().any(|choice| choice.id == id) {
            choices.push(Choice {
                id: id.to_string(),
                name: format!("{gone} {id}").trim().to_string(),
            });
        }
    }
    choices
}

/// A choice of a filter form: `components/forms/filter_select.html`.
#[derive(Serialize)]
pub struct Select {
    pub name: &'static str,
    pub label: String,
    pub options: Vec<SelectOption>,
}

#[derive(Serialize)]
pub struct SelectOption {
    pub value: String,
    pub label: String,
    pub picked: bool,
}

impl SelectOption {
    /// `name`: its text.
    pub fn of(value: &str, name: &str, picked: bool) -> Self {
        Self {
            value: value.to_owned(),
            label: text(name),
            picked,
        }
    }
}

/// The name of the channel `id`, or the id for one Discord doesn't list.
pub fn channel_name(id: &str, channels: &[Choice]) -> String {
    channels
        .iter()
        .find(|channel| channel.id == id)
        .map_or_else(|| format!("#{id}"), |channel| channel.name.clone())
}

/// A color that may be left unpicked: `components/forms/optional_color.html`.
#[derive(Serialize)]
pub struct Color {
    pub name: &'static str,
    pub label: String,
    pub value: String,
    pub usual: &'static str,
}

/// A channel of Discord with the sign of its kind before its name.
pub fn with_sign(channel: &Value) -> Choice {
    let sign = match channel["type"].as_str() {
        Some("voice") => "🔊",
        Some("forum") => "💬",
        Some("media") => "📷",
        Some("thread") => "🧵",
        Some("announcement") => "📢",
        _ => "#",
    };
    Choice {
        id: channel["id"].as_str().unwrap_or_default().to_string(),
        name: format!("{sign} {}", channel["name"].as_str().unwrap_or_default()),
    }
}
