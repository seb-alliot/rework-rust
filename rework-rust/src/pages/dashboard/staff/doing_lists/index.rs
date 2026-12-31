//! The lists of the server, each on its card, and the form that makes or
//! changes one.
use runique::prelude::*;

use super::{
    Rights,
    kinds::{Choice, MODULES, source_name},
    saved::List,
};
use base_writing::sent_values::Filled;
use tools::{
    forms::menu_items::MenuItem,
    page::page_links::query_of,
    writing::translated_texts::{text, text_with},
};

/// A list or a step to add, in the addresses.
pub const NEW: &str = "new";
/// The form of the buttons without a field: `component action_form`.
pub const DEEDS: &str = "dl-deeds";

#[derive(Serialize)]
pub struct ListCard<'a> {
    id: &'a str,
    key: &'a str,
    name: &'a str,
    description: Option<&'a str>,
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

impl<'a> ListCard<'a> {
    pub fn of(list: &'a List, lists: &str, rights: Rights) -> Self {
        let (total, done) = (list.counts.total, list.counts.done);
        Self {
            id: &list.id,
            key: &list.key,
            name: &list.name,
            description: list.description.filled(),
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
pub struct ListForm<'a> {
    title: String,
    /// Where it is sent.
    address: String,
    closes_to: &'a str,
    is_new: bool,
    name: &'a str,
    key: &'a str,
    description: &'a str,
    modules: [LinkedModule; 2],
}

/// A module whose elements the list may pin.
#[derive(Serialize)]
struct LinkedModule {
    #[serde(flatten)]
    choice: Choice<'static>,
    is_linked: bool,
}

impl<'a> ListForm<'a> {
    /// The form `list` is changed with, a new one without. `closes_to`: the page it is
    /// on.
    pub fn of(list: Option<&'a List>, lists: &str, closes_to: &'a str) -> Self {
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
            closes_to,
            is_new: list.is_none(),
            name: list.map_or("", |list| &list.name),
            key: list.map_or("", |list| &list.key),
            description: list
                .and_then(|list| list.description.as_deref())
                .unwrap_or_default(),
            modules: MODULES.map(|module| LinkedModule {
                choice: Choice::of(module, source_name(module)),
                is_linked: linked.iter().any(|linked| linked == module),
            }),
        }
    }
}
