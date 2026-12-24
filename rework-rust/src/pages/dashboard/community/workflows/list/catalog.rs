//! What the automations can be made of.
use std::{collections::HashMap, sync::LazyLock};

use runique::{
    prelude::{serde_json, *},
    translation::{Lang, t},
};

#[derive(Deserialize)]
pub struct Catalog {
    pub(super) triggers: HashMap<String, Trigger>,
    pub(super) steps: HashMap<String, Step>,
    pub(super) paused: Vec<String>,
    pub templates: Vec<Template>,
}

#[derive(Deserialize)]
pub(super) struct Trigger {
    /// The key of its text, in `workflows.json`.
    pub(super) sentence: String,
    pub(super) icon: String,
}

#[derive(Deserialize)]
pub(super) struct Step {
    /// The key of its text, in `workflows.json`.
    pub(super) label: String,
    /// The French name the bot writes at the start of its errors.
    pub(super) said_by_bot: String,
}

#[derive(Deserialize)]
pub struct Template {
    pub id: String,
    pub icon: String,
}

pub static CATALOG: LazyLock<Catalog> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../catalog.json"))
        .expect("catalog.json, written by scripts/workflow_from_shared.mjs")
});

/// A text of the catalogue, in French when the visitor's language lacks it.
pub(super) fn catalog_text(name: &str) -> String {
    let key = format!("workflows.{name}");
    let found = t(&key);
    if found == key {
        Lang::from("fr").get(&key).into_owned()
    } else {
        found.into_owned()
    }
}
