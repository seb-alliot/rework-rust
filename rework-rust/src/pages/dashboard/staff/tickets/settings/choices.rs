//! What the settings offer to pick, and what was picked and is gone.
use runique::prelude::{
    serde_json::{Map, Value},
    *,
};

use pages_core::dashboard::shared::{forms::form_choices::Choice, writing::translated_texts::text};

#[derive(Serialize)]
pub(super) struct Offered {
    pub(super) value: &'static str,
    pub(super) label: String,
    pub(super) title: String,
}

pub(super) fn options(pairs: &[(&'static str, &str)]) -> Vec<Offered> {
    pairs
        .iter()
        .map(|&(value, label)| Offered {
            value,
            label: text(label),
            title: String::new(),
        })
        .collect()
}

#[derive(Serialize)]
pub(super) struct StaffServer {
    pub(super) name: String,
    pub(super) categories: Vec<Choice>,
}

/// `/staff-server/channels`.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct StaffAnswer {
    pub(super) staff_guild_id: Option<String>,
    pub(super) staff_guild_name: Option<String>,
    #[serde(default)]
    pub(super) categories: Vec<Choice>,
}

/// The lists of the server, `None` when Discord didn't answer.
pub(super) struct Lists<'a> {
    pub(super) channels: Option<&'a [Choice]>,
    pub(super) categories: Option<&'a [Choice]>,
    pub(super) roles: Option<&'a [Choice]>,
}

pub(super) fn string(object: &Map<String, Value>, name: &str) -> String {
    object
        .get(name)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

pub(super) fn strings(object: &Map<String, Value>, name: &str) -> Vec<String> {
    object
        .get(name)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect()
}

/// The ids picked, named as the server names them; one it no longer has keeps
/// its id, so that saving doesn't drop it.
pub(super) fn picked_choices(ids: &[String], list: Option<&[Choice]>) -> Vec<Choice> {
    ids.iter()
        .filter(|id| !id.is_empty())
        .map(|id| Choice {
            id: id.clone(),
            name: list
                .and_then(|list| list.iter().find(|choice| choice.id == *id))
                .map_or_else(|| id.clone(), |choice| choice.name.clone()),
        })
        .collect()
}

/// Saved, but the server no longer has it: the module wouldn't work.
pub(super) fn is_gone(id: &str, list: Option<&[Choice]>) -> bool {
    list.is_some_and(|list| {
        !id.is_empty() && !list.is_empty() && !list.iter().any(|choice| choice.id == id)
    })
}
