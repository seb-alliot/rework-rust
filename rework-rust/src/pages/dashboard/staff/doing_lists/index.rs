//! The lists of the server, each on its card, and the form that makes or
//! changes one.
use runique::prelude::serde_json::{self, json};
use runique::prelude::*;

use super::{
    Rights,
    kinds::{Choice, MODULES, source_name},
    saved::List,
};
use crate::pages::dashboard::shared::{
    menu_items::MenuItem,
    translated_texts::{text, text_with},
};

/// What a script does from a menu: `doing_lists.js` reads these.
const EDIT_LIST: &str = "edit-list";
pub const ADD_STEP: &str = "add-step";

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

/// The menu of a list, and what its form is filled with to change it.
#[derive(Serialize)]
pub struct ListOptions {
    label: String,
    items: Vec<MenuItem>,
    /// `{id, name, key, description, modules}`, for the script.
    saved: String,
}

impl ListOptions {
    /// `lists`: the page of all the lists. On the page of a list, `on_board`, a
    /// step can be added and the page is left once the list is deleted.
    pub fn of(list: &List, api: &str, lists: &str, rights: Rights, on_board: bool) -> Self {
        let mut items = vec![MenuItem {
            label: text("dl_edit"),
            icon: "pencil",
            step: EDIT_LIST,
            ..MenuItem::default()
        }];
        if on_board {
            items.push(MenuItem {
                label: text("dl_column_add"),
                icon: "plus",
                step: ADD_STEP,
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
                writes: format!("DELETE {api}/{}", list.id),
                confirms: asked.join("\n\n"),
                goes_to: if on_board {
                    lists.to_string()
                } else {
                    String::new()
                },
                ..MenuItem::default()
            });
        }
        let saved = json!({
            "id": list.id,
            "name": list.name,
            "key": list.key,
            "description": list.description,
            "modules": list.modules,
        });
        Self {
            label: text_with("dl_list_options", &[("name", &list.name)]),
            items,
            saved: saved.to_string(),
        }
    }
}

impl ListCard {
    pub fn of(list: &List, api: &str, lists: &str, rights: Rights) -> Self {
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
            options: ListOptions::of(list, api, lists, rights, false),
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

/// What the form of a list needs.
#[derive(Serialize)]
pub struct ListForm {
    /// Where a list is made; one is changed at `{api}/{id}`.
    api: String,
    /// The page of the lists: the one of a new list is under it.
    lists: String,
    modules: Vec<Choice>,
    /// The steps a new list starts with, as the body takes them.
    first_steps: String,
}

impl ListForm {
    pub fn of(api: &str, lists: &str) -> Self {
        let first_steps = [
            text("dl_status_todo"),
            text("dl_status_doing"),
            text("dl_status_done"),
        ];
        Self {
            api: api.to_string(),
            lists: lists.to_string(),
            modules: MODULES
                .iter()
                .map(|module| Choice::of(module, source_name(module)))
                .collect(),
            first_steps: serde_json::to_string(&first_steps).unwrap_or_default(),
        }
    }
}
