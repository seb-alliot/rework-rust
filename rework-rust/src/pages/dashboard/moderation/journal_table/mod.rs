//! The journal of a server, as a table to search, filter and sort: what the staff
//! changed in the dashboard (`activity_log`), or what happened on Discord
//! (`discord_logs`).
pub mod details;

use std::collections::BTreeSet;

use chrono_tz::Tz;
use runique::prelude::*;

use self::details::{Author, Details, Names};
use crate::common::format::name_sort_key;
use crate::pages::dashboard::shared::{
    form_choices::{Select, SelectOption},
    page_links::link_to,
    translated_texts::{day, number, text, text_with},
};

/// What the bot writes for what it did by itself.
const AUTOMATIC: &str = "Automatique";
/// What the bot writes for what Discord told it.
const FROM_DISCORD: &str = "discord";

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

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    user: String,
    pub action: String,
    pub module: String,
    pub event_type: String,
    source: Option<String>,
    details: String,
    channel_id: Option<String>,
    date_iso: DateTime<Utc>,
}

#[derive(Deserialize)]
struct Named {
    id: String,
    name: String,
}

/// An entry, with what its text says.
pub struct Line {
    pub entry: Entry,
    pub author: Author,
    pub channel: String,
    details: Details,
}

/// As `components/dashboard/journal_table.html` takes it.
#[derive(Serialize)]
pub struct JournalTable {
    title: String,
    icon: &'static str,
    query: String,
    sort: &'static str,
    order: &'static str,
    /// The page without any filter.
    address: String,
    is_filtered: bool,
    reset_label: String,
    search: String,
    search_label: String,
    details_label: String,
    empty: String,
    empty_hint: String,
    has_channels: bool,
    selects: Vec<Select>,
    count: String,
    columns: Vec<Heading>,
    rows: Vec<Row>,
    totals: Vec<Total>,
}

#[derive(Serialize)]
struct Heading {
    label: String,
    href: String,
    /// `ascending`, `descending` or `none`, as `aria-sort` takes them.
    sorted: &'static str,
}

#[derive(Serialize)]
struct Row {
    time: String,
    date: String,
    user: String,
    /// The member's file.
    file: Option<String>,
    channel: String,
    module: String,
    module_page: Option<String>,
    action: String,
    details: Details,
    kind: String,
    is_automatic: bool,
}

#[derive(Serialize)]
struct Total {
    label: String,
    value: String,
    note: String,
}

impl Entry {
    pub fn is_of_discord(&self) -> bool {
        self.source.as_deref() == Some(FROM_DISCORD)
    }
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
        let is_found = [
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

impl Journal {
    pub fn table(&self, state: State, asked: Asked, guild_id: &str, zone: &Tz) -> JournalTable {
        let State {
            audit_trail,
            discord_channels,
            discord_voice_channels,
            discord_roles,
            ..
        } = state;
        let names = Names {
            guild_id: guild_id.to_string(),
            channels: by_id(discord_channels.into_iter().chain(discord_voice_channels)),
            roles: by_id(discord_roles),
            ..Default::default()
        };
        let lines: Vec<Line> = audit_trail
            .into_iter()
            .filter(self.keeps)
            .map(|entry| Line::of(entry, &names))
            .collect();
        let selects = self.selects(&lines, &asked);
        let totals = self.totals_of(&lines);
        let total = lines.len();

        let mut shown: Vec<Line> = lines
            .into_iter()
            .filter(|line| asked.accepts(line, self.columns))
            .collect();
        let sorted_by = asked.column(self.columns);
        let order = asked.order(sorted_by.key);
        match sorted_by.of {
            Some(of) => shown.sort_by_cached_key(|line| name_sort_key(of(line))),
            None => shown.sort_by_key(|line| line.entry.date_iso),
        }
        if order == "desc" {
            shown.reverse();
        }

        let is_plain = asked.q.is_empty()
            && self
                .columns
                .iter()
                .all(|column| asked.filter(column.key).is_empty())
            && sorted_by.key == "date"
            && order == "desc";
        let (count_text, filtered_name, total_name) = self.count;
        JournalTable {
            title: text(self.title),
            icon: self.icon,
            sort: sorted_by.key,
            order,
            address: link_to(guild_id, self.path),
            is_filtered: !is_plain,
            reset_label: text(self.reset),
            search: text(self.search),
            search_label: text(self.search_label),
            details_label: text(self.details),
            empty: text(self.empty),
            empty_hint: self.empty_hint.map(text).unwrap_or_default(),
            has_channels: self.columns.iter().any(|column| column.key == "channel"),
            selects,
            count: text_with(
                count_text,
                &[
                    (filtered_name, &count(shown.len())),
                    (total_name, &count(total)),
                ],
            ),
            columns: self
                .columns
                .iter()
                .map(|column| Heading {
                    label: text(column.label),
                    href: self.sorted_by(column, &asked, guild_id),
                    sorted: match order {
                        _ if column.key != sorted_by.key => "none",
                        "asc" => "ascending",
                        _ => "descending",
                    },
                })
                .collect(),
            rows: shown
                .into_iter()
                .map(|line| self.row(line, guild_id, zone))
                .collect(),
            totals,
            query: asked.q,
        }
    }

    /// The same filters, sorted by `column`; the other way round when it
    /// already is.
    fn sorted_by(&self, column: &Column, asked: &Asked, guild_id: &str) -> String {
        let current = asked.column(self.columns).key;
        let order = if current == column.key && asked.order(current) == "asc" {
            "desc"
        } else {
            "asc"
        };
        let mut address = format!(
            "{}?sort={}&order={order}",
            link_to(guild_id, self.path),
            column.key
        );
        let filters = self
            .columns
            .iter()
            .map(|column| (column.key, asked.filter(column.key)));
        for (key, value) in filters.chain([("q", asked.q.as_str())]) {
            if !value.is_empty() {
                address.push_str(&format!("&{key}={}", urlencoding::encode(value)));
            }
        }
        address
    }

    fn selects(&self, lines: &[Line], asked: &Asked) -> Vec<Select> {
        self.columns
            .iter()
            .filter_map(|column| Some(select_of(column, column.of?, lines, asked)))
            .collect()
    }

    fn totals_of(&self, lines: &[Line]) -> Vec<Total> {
        let values = [
            lines.len(),
            values_of(lines, |line| &line.entry.module).len(),
            values_of(lines, |line| &line.author.name).len(),
        ];
        self.totals
            .iter()
            .zip(values)
            .map(|((label, note), value)| Total {
                label: text(label),
                value: count(value),
                note: text(note),
            })
            .collect()
    }

    fn row(&self, line: Line, guild_id: &str, zone: &Tz) -> Row {
        let Line {
            entry,
            author,
            channel,
            details,
        } = line;
        let module = entry.module.trim().to_lowercase();
        let page = self.module_pages.iter().find(|(name, _)| *name == module);
        let is_automatic = entry.event_type == AUTOMATIC;
        Row {
            time: entry
                .date_iso
                .with_timezone(zone)
                .format("%H:%M:%S")
                .to_string(),
            date: day(&entry.date_iso, zone),
            user: author.name,
            file: author
                .id
                .map(|id| link_to(guild_id, &format!("/members/{id}"))),
            channel,
            module_page: page.map(|(_, page)| link_to(guild_id, page)),
            module: entry.module,
            action: entry.action,
            details,
            kind: if is_automatic {
                text("lg_type_auto")
            } else {
                entry.event_type
            },
            is_automatic,
        }
    }
}

impl Line {
    fn of(entry: Entry, names: &Names) -> Self {
        let details = Details::of(&entry.details, entry.channel_id.as_deref(), names);
        Self {
            author: Author::of(&entry.user, &entry.details),
            channel: match details.channel_id() {
                None => text("lg_not_specified"),
                Some(id) => names
                    .channels
                    .get(id)
                    .map_or_else(|| text("lg_unknown_channel"), |name| format!("#{name}")),
            },
            details,
            entry,
        }
    }
}

fn by_id(named: impl IntoIterator<Item = Named>) -> HashMap<String, String> {
    named
        .into_iter()
        .map(|named| (named.id, named.name))
        .collect()
}

fn count(lines: usize) -> String {
    number(i64::try_from(lines).unwrap_or(i64::MAX))
}

/// The values of a column, each once.
fn values_of(lines: &[Line], of: fn(&Line) -> &str) -> BTreeSet<&str> {
    lines.iter().map(of).collect()
}

fn select_of(column: &Column, of: fn(&Line) -> &str, lines: &[Line], asked: &Asked) -> Select {
    let picked = asked.filter(column.key);
    let label = text(column.label);
    let mut values: Vec<&str> = values_of(lines, of).into_iter().collect();
    values.sort_by_cached_key(|value| name_sort_key(value));
    let everything = SelectOption {
        value: String::new(),
        label: format!("{label} : {}", text("common_all").to_lowercase()),
        picked: picked.is_empty(),
    };
    let options = values.into_iter().map(|value| SelectOption {
        value: value.to_string(),
        label: value.to_string(),
        picked: value == picked,
    });
    Select {
        name: column.key,
        options: std::iter::once(everything).chain(options).collect(),
        label,
    }
}
