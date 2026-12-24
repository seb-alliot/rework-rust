//! What the member put aside, and until when.
use chrono::{SubsecRound, TimeDelta};
use runique::prelude::*;

use super::{HomeTasks, Task};
use crate::writes::TODO_FORM;
use pages_core::dashboard::shared::{forms::menu_items::MenuItem, writing::translated_texts::text};

/// A snoozed subject comes back after three days.
const LONGEST_SNOOZE_DAYS: i64 = 3;

/// Those that can only be snoozed.
pub(super) const ONLY_SNOOZED: [&str; 2] = ["bot_permissions", "broken_references"];

/// What the member put aside (`preferences::home_todo`).
#[derive(Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct PutAside {
    hidden_tasks: Vec<String>,
    snoozed_tasks: HashMap<String, Snooze>,
    pub(super) hidden_setup: Vec<String>,
    pub(super) setup_hidden: bool,
}

#[derive(Serialize, Deserialize)]
struct Snooze {
    count: i64,
    at: DateTime<Utc>,
}

impl PutAside {
    /// A snoozed subject comes back when it grows, or in time.
    pub(super) fn hides(&self, task: &Task) -> bool {
        self.hidden_tasks.contains(&task.key)
            || self.snoozed_tasks.get(&task.key).is_some_and(|snooze| {
                task.count <= snooze.count
                    && Utc::now() - snooze.at < TimeDelta::days(LONGEST_SNOOZE_DAYS)
            })
    }

    /// Forgets the snoozes that hide nothing any more: a subject emptied, then back
    /// with fewer things, would stay hidden. Whether there was any.
    pub fn prune(&mut self, home: &HomeTasks) -> bool {
        let before = self.snoozed_tasks.len();
        self.snoozed_tasks.retain(|key, snooze| {
            let task = home.tasks.iter().find(|task| task.key == *key);
            task.is_some_and(|task| task.count <= snooze.count)
                && Utc::now() - snooze.at < TimeDelta::days(LONGEST_SNOOZE_DAYS)
        });
        self.snoozed_tasks.len() < before
    }

    /// What a menu of the list does to the subject or the step `key`, which held
    /// `count` things. `false` for a deed that doesn't exist.
    pub fn change(&mut self, deed: &str, key: &str, count: i64) -> bool {
        let add = |list: &mut Vec<String>| {
            if list.iter().all(|kept| kept != key) {
                list.push(key.to_string());
            }
        };
        match deed {
            "snooze" => {
                let at = Utc::now().trunc_subsecs(3);
                self.snoozed_tasks
                    .insert(key.to_string(), Snooze { count, at });
            }
            "hide" => {
                add(&mut self.hidden_tasks);
                self.snoozed_tasks.remove(key);
            }
            "skip-step" => add(&mut self.hidden_setup),
            "hide-setup" => self.setup_hidden = true,
            "restore" => *self = Self::default(),
            _ => return false,
        }
        true
    }
}

/// An item of the menus of the list. `name`: that of its text.
pub(super) fn menu_item(name: &str, icon: &'static str, sends: String) -> MenuItem {
    MenuItem {
        label: text(name),
        description: text(&format!("{name}_desc")),
        icon,
        sends,
        form: TODO_FORM,
        undo: text("home_todo_hidden_toast"),
        ..MenuItem::default()
    }
}
