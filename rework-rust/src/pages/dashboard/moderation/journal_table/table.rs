//! The table: its columns, its filters and its rows.
use std::collections::BTreeSet;

use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::{
    Asked, Column, Journal, State,
    entries::{AUTOMATIC, Line, by_id},
};
use crate::details::{Details, Names};
use base_writing::{format::name_sort_key, journal_texts::translated};
use tools::{
    forms::form_choices::{Select, SelectOption},
    page::page_links::link_to,
    writing::translated_texts::{day, labeled, number, text, text_with},
};

/// As `components/dashboard/journal_table.html` takes it.
#[derive(Serialize)]
pub struct JournalTable {
    title: String,
    icon: &'static str,
    query: String,
    pub(super) sort: &'static str,
    pub(super) order: &'static str,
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
                address.push('&');
                address.push_str(key);
                address.push('=');
                address.push_str(&runique::urlencoding::encode(value));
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
            module: translated(&entry.module),
            action: translated(&entry.action),
            details,
            kind: if is_automatic {
                text("lg_type_auto")
            } else {
                translated(&entry.event_type)
            },
            is_automatic,
        }
    }
}

pub(super) fn count(lines: usize) -> String {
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
    values.sort_by_cached_key(|value| name_sort_key(&translated(value)));
    let everything = SelectOption {
        value: String::new(),
        label: labeled(&label, text("common_all").to_lowercase()),
        picked: picked.is_empty(),
    };
    let options = values.into_iter().map(|value| SelectOption {
        value: value.to_string(),
        label: if column.key == "user" || column.key == "channel" {
            value.to_string()
        } else {
            translated(value)
        },
        picked: value == picked,
    });
    Select {
        name: column.key,
        options: std::iter::once(everything).chain(options).collect(),
        label,
    }
}
