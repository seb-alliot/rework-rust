//! The journal of a server, as a table to search, filter and sort: what the staff
//! changed in the dashboard (`activity_log`), or what happened on Discord
//! (`discord_logs`).
pub mod details;
mod entries;
mod table;

use runique::prelude::*;

use base_writing::journal_texts::translated;
use entries::{Line, Named};

pub use entries::Entry;
pub use table::JournalTable;

/// A journal, and its texts by their names.
pub struct Journal {
    pub path: &'static str,
    pub title: &'static str,
    pub icon: &'static str,
    pub columns: &'static [Column],
    /// Of all the entries, its own.
    pub keeps: fn(&Entry) -> bool,
    /// The page of each module; a module that isn't here stays a text.
    pub module_pages: &'static [(&'static str, &'static str)],
    pub details: &'static str,
    pub search: &'static str,
    pub search_label: &'static str,
    pub reset: &'static str,
    pub empty: &'static str,
    pub empty_hint: Option<&'static str>,
    /// Then the names it gives to the entries shown, and to them all.
    pub count: (&'static str, &'static str, &'static str),
    /// The entries, the modules and the members: a label and a note.
    pub totals: [(&'static str, &'static str); 3],
}

/// A column to filter and sort by. The details go before the last one.
pub struct Column {
    pub key: &'static str,
    pub label: &'static str,
    /// `None` for the date, which isn't filtered.
    pub of: Option<fn(&Line) -> &str>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Asked {
    q: String,
    user: String,
    channel: String,
    module: String,
    action: String,
    #[serde(rename = "type")]
    kind: String,
    sort: String,
    order: String,
}

/// `/state`, of which a page reads the journal and the names it mentions.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub guild_name: String,
    audit_trail: Vec<Entry>,
    discord_channels: Vec<Named>,
    #[serde(default)]
    discord_voice_channels: Vec<Named>,
    discord_roles: Vec<Named>,
}

impl Asked {
    /// The latest first, when nothing is asked.
    fn column(&self, columns: &'static [Column]) -> &'static Column {
        columns
            .iter()
            .find(|column| column.key == self.sort)
            .unwrap_or(&columns[0])
    }

    fn order(&self, sorted_by: &str) -> &'static str {
        match (self.order.as_str(), sorted_by) {
            ("asc", _) => "asc",
            ("desc", _) | (_, "date") => "desc",
            _ => "asc",
        }
    }

    /// The value the column `key` is filtered by, empty for none.
    fn filter(&self, key: &str) -> &str {
        match key {
            "user" => &self.user,
            "channel" => &self.channel,
            "module" => &self.module,
            "action" => &self.action,
            "type" => &self.kind,
            _ => "",
        }
    }

    fn accepts(&self, line: &Line, columns: &[Column]) -> bool {
        let searched = self.q.trim().to_lowercase();
        let entry = &line.entry;
        // As written, and as shown.
        let [action, module] = [&entry.action, &entry.module].map(|written| translated(written));
        let is_found = [
            &action,
            &module,
            &entry.action,
            &entry.details,
            &entry.module,
            &line.author.name,
        ]
        .into_iter()
        .any(|text| text.to_lowercase().contains(&searched));
        is_found
            && columns.iter().all(|column| {
                let wanted = self.filter(column.key);
                wanted.is_empty() || column.of.is_none_or(|of| of(line) == wanted)
            })
    }
}
