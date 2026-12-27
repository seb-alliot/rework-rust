//! What the settings offer to pick, and what was picked and is gone.
use std::borrow::Cow;

use runique::prelude::{
    serde_json::{Map, Value},
    *,
};

use tools::{forms::form_choices::Choice, writing::translated_texts::text};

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
pub(super) struct StaffServer<'a> {
    pub(super) name: &'a str,
    pub(super) categories: &'a [Choice],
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
#[derive(Clone, Copy)]
pub(super) struct Lists<'a> {
    pub(super) channels: Option<&'a [Choice]>,
    pub(super) categories: Option<&'a [Choice]>,
    pub(super) roles: Option<&'a [Choice]>,
    /// The categories of the server of the staff.
    pub(super) staff_categories: Option<&'a [Choice]>,
}

/// A field as the page holds it.
#[derive(Serialize)]
#[serde(untagged)]
pub enum Field<'a> {
    Text(Cow<'a, str>),
    Switch(bool),
    Ids(Vec<&'a str>),
}

/// The fields of the settings, or of a kind of ticket, by name.
pub(super) type Fields<'a> = HashMap<&'static str, Field<'a>>;

/// The choices picked in each list, named.
pub(super) type Picks<'a> = HashMap<&'static str, Vec<Picked<'a>>>;

#[derive(Serialize)]
pub struct Picked<'a> {
    id: &'a str,
    name: &'a str,
}

impl<'a> From<&'a str> for Field<'a> {
    fn from(text: &'a str) -> Self {
        Self::Text(text.into())
    }
}

pub(super) fn string<'a>(object: &'a Map<String, Value>, name: &str) -> &'a str {
    let value = object.get(name).and_then(Value::as_str);
    value.unwrap_or_default()
}

pub(super) fn strings<'a>(object: &'a Map<String, Value>, name: &str) -> Vec<&'a str> {
    let values = object.get(name).and_then(Value::as_array);
    let values = values.into_iter().flatten();
    values.filter_map(Value::as_str).collect()
}

/// The objects of the list `name`.
pub(super) fn objects<'a>(
    object: &'a Map<String, Value>,
    name: &str,
) -> impl Iterator<Item = &'a Map<String, Value>> + use<'a> {
    let values = object.get(name).and_then(Value::as_array);
    let values = values.into_iter().flatten();
    values.filter_map(Value::as_object)
}

/// The ids picked, named as the server names them; one it no longer has keeps
/// its id, so that saving doesn't drop it.
pub(super) fn picked_choices<'a>(ids: &[&'a str], list: Option<&'a [Choice]>) -> Vec<Picked<'a>> {
    let named = |id: &str| list?.iter().find(|choice| choice.id == id);
    ids.iter()
        .filter(|id| !id.is_empty())
        .map(|id| Picked {
            id,
            name: named(id).map_or(id, |choice| &choice.name),
        })
        .collect()
}

/// Saved, but the server no longer has it: the module wouldn't work.
pub(super) fn is_gone(id: &str, list: Option<&[Choice]>) -> bool {
    list.is_some_and(|list| {
        !id.is_empty() && !list.is_empty() && !list.iter().any(|choice| choice.id == id)
    })
}
