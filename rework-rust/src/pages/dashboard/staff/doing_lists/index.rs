//! The lists of the server, each on its card, and the form that makes or
//! changes one.
use runique::prelude::*;

use super::{
    Rights,
    kinds::{Choice, MODULES, source_name},
    saved::List,
};
use pages_core::dashboard::shared::{
    forms::menu_items::MenuItem,
    page::page_links::query_of,
    writing::translated_texts::{text, text_with},
};

/// A list or a step to add, in the addresses.
pub const NEW: &str = "new";
/// The form of the buttons without a field: `component action_form`.
pub const DEEDS: &str = "dl-deeds";

#[derive(Serialize)]
pub struct ListCard {
    id: String,
    key: String,
    name: String,
    description: Option<String>,
    href: String,
    /// `3/8 terminée(s)`.
    progress: String,
    /// How far the bar goes: `37.5%`.
    done_share: String,
    /// The modules whose elements can be pinned in it, by their name.
    modules: Vec<String>,
    options: ListOptions,
}

/// The menu of a list.
#[derive(Serialize)]
pub struct ListOptions {
    label: String,
    items: Vec<MenuItem>,
}

impl ListOptions {
    /// `lists`: the page of all the lists. On the page of a list, `on_board`, a
    /// step can be added and the page is left once the list is deleted.
    pub fn of(list: &List, lists: &str, rights: Rights, on_board: bool) -> Self {
        let own = format!("{lists}/{}", list.id);
        let opens_on = if on_board { own.as_str() } else { lists };
        let mut items = vec![MenuItem {
            label: text("dl_edit"),
            icon: "pencil",
            href: format!("{opens_on}{}", query_of(&[("list", &list.id)])),
            ..MenuItem::default()
        }];
        if on_board {
            items.push(MenuItem {
                label: text("dl_column_add"),
                icon: "plus",
                href: format!("{own}{}", query_of(&[("step", NEW)])),
                ..MenuItem::default()
            });
        }
        if rights.may_delete {
            let mut asked = vec![
                text_with("dl_delete_title", &[("name", &list.name)]),
                text("dl_delete_desc"),
            ];
            if list.counts.total > 0 {
                let count = list.counts.total.to_string();
                let impact = text_with("dl_delete_impact", &[("count", &count)]);
                asked.push(format!("• {impact}"));
            }
            items.push(MenuItem {
                label: text("common_delete"),
                icon: "trash-2",
                sends: format!("{own}/delete{}", if on_board { "?leaves=1" } else { "" }),
                form: DEEDS,
                confirms: asked.join("\n\n"),
                tone: "danger",
                ..MenuItem::default()
            });
        }
        Self {
            label: text_with("dl_list_options", &[("name", &list.name)]),
            items,
        }
    }
}

impl ListCard {
    pub fn of(list: &List, lists: &str, rights: Rights) -> Self {
        let (total, done) = (list.counts.total, list.counts.done);
        Self {
            id: list.id.clone(),
            key: list.key.clone(),
            name: list.name.clone(),
            description: list.description.clone().filter(|text| !text.is_empty()),
            href: format!("{lists}/{}", list.id),
            progress: text_with(
                "dl_list_progress",
                &[("done", &done.to_string()), ("total", &total.to_string())],
            ),
            done_share: share(done, total),
            modules: list.modules.iter().map(|name| source_name(name)).collect(),
            options: ListOptions::of(list, lists, rights, false),
        }
    }
}

/// `done` out of `total` as the width of a bar.
pub fn share(done: i64, total: i64) -> String {
    if total <= 0 {
        return "0%".to_string();
    }
    format!("{:.2}%", done as f64 / total as f64 * 100.0)
}

/// The form of a list, new or changed.
#[derive(Serialize)]
pub struct ListForm {
    title: String,
    /// Where it is sent.
    address: String,
    closes_to: String,
    is_new: bool,
    name: String,
    key: String,
    description: String,
    modules: Vec<LinkedModule>,
}

/// A module whose elements the list may pin.
#[derive(Serialize)]
struct LinkedModule {
    #[serde(flatten)]
    choice: Choice,
    is_linked: bool,
}

impl ListForm {
    /// The form `list` is changed with, a new one without. `closes_to`: the page it is
    /// on.
    pub fn of(list: Option<&List>, lists: &str, closes_to: &str) -> Self {
        let linked = list.map(|list| list.modules.as_slice()).unwrap_or_default();
        Self {
            title: text(match list {
                Some(_) => "dl_form_edit_title",
                None => "dl_form_create_title",
            }),
            address: match list {
                Some(list) if closes_to == lists => format!("{lists}/{}/details", list.id),
                // The page of the list, shown again then.
                Some(list) => format!("{lists}/{}/details?on_board=1", list.id),
                None => lists.to_string(),
            },
            closes_to: closes_to.to_string(),
            is_new: list.is_none(),
            name: list.map(|list| list.name.clone()).unwrap_or_default(),
            key: list.map(|list| list.key.clone()).unwrap_or_default(),
            description: list
                .and_then(|list| list.description.clone())
                .unwrap_or_default(),
            modules: MODULES
                .iter()
                .map(|module| LinkedModule {
                    choice: Choice::of(module, source_name(module)),
                    is_linked: linked.iter().any(|linked| linked == module),
                })
                .collect(),
        }
    }
}
