//! The list, day by day.
use runique::{
    chrono::{NaiveDate, TimeDelta},
    prelude::*,
};

use super::{
    DAYS_PATH, ENTRIES_PATH,
    address::{Address, Source},
    entries::{LogEntry, TargetKind},
    module_pages::{color_of, page_of},
    reading::Listing,
    server_names::{Person, ServerNames},
};
use base_web::page_cursor;
use base_writing::journal_texts::translated;
use tools::{
    page::page_links::link_to,
    writing::{
        clock::{Clock, long_day},
        translated_texts::{number, text, text_with},
    },
};

/// The others of the day unfold.
const SHOWN_BY_DAY: usize = 6;

/// Entries cut by day, and how to get the days before.
pub struct Days {
    pub days: Vec<(NaiveDate, Vec<LogEntry>)>,
    /// The cursor, and how many days are left when it is known.
    next: Option<(String, Option<usize>)>,
}

/// As `logs_days` of `components/logs/timeline.html` takes them.
#[derive(Default, Serialize)]
pub struct ShownDays {
    pub days: Vec<ShownDay>,
    pub more: Option<More>,
}

#[derive(Serialize)]
pub struct ShownDay {
    key: String,
    title: String,
    count: String,
    more: Option<String>,
    entries: Vec<Row>,
}

#[derive(Serialize)]
pub struct More {
    address: String,
    label: String,
}

#[derive(Serialize)]
struct Row {
    id: String,
    address: String,
    is_on: bool,
    time: String,
    actor: Person,
    verb: String,
    target: Option<RowTarget>,
    detail: String,
    module: String,
    color: &'static str,
    module_href: Option<String>,
    module_label: String,
    channel: Option<String>,
    is_sensitive: bool,
    is_undone: bool,
}

#[derive(Serialize)]
struct RowTarget {
    kind: TargetKind,
    color: &'static str,
    #[serde(flatten)]
    person: Person,
}

impl Days {
    /// The first `most` days of `listing`.
    pub fn of(listing: Listing, most: usize, clock: &Clock) -> Self {
        let mut days: Vec<(NaiveDate, Vec<LogEntry>)> = Vec::new();
        for entry in listing.entries {
            let day = clock.date(&entry.at);
            match days.last_mut().filter(|(last, _)| *last == day) {
                Some((_, entries)) => entries.push(entry),
                None => days.push((day, vec![entry])),
            }
        }
        let hidden = days.len().saturating_sub(most);
        days.truncate(most);
        let last = days.last().and_then(|(_, entries)| entries.last());
        let next = match (last, listing.next) {
            (Some(last), next) if hidden > 0 => {
                let cursor = page_cursor::of_date(&last.at.naive_utc(), &last.id);
                Some((cursor, next.is_none().then_some(hidden)))
            }
            (_, next) => next.map(|next| (next, None)),
        };
        Self { days, next }
    }

    pub fn is_last(&self) -> bool {
        self.next.is_none()
    }

    pub fn entries(&self) -> impl Iterator<Item = &LogEntry> {
        self.days.iter().flat_map(|(_, entries)| entries)
    }

    /// `opened`: the entry beside the list.
    pub fn show(
        &self,
        address: &Address,
        opened: &str,
        names: &ServerNames,
        clock: &Clock,
    ) -> ShownDays {
        let guild_id = &names.names.guild_id;
        let source = address.view.source;
        let days = self.days.iter().map(|(day, entries)| {
            let count = entries.len();
            let more = count.checked_sub(SHOWN_BY_DAY).filter(|more| *more > 0);
            ShownDay {
                key: day.to_string(),
                title: day_name(*day, clock),
                count: counted(count, source),
                more: more.map(|more| text_with("lgj_show_more", &[("n", &more.to_string())])),
                entries: entries
                    .iter()
                    .map(|entry| Row::of(entry, address, opened, names, clock))
                    .collect(),
            }
        });
        let more = self.next.as_ref().map(|(cursor, left)| More {
            address: address.to(guild_id, DAYS_PATH, &[("after", cursor)]),
            label: match left {
                Some(left) => text_with("lgj_more_days", &[("n", &left.to_string())]),
                None => text("lgj_more_days_unknown"),
            },
        });
        ShownDays {
            days: days.collect(),
            more,
        }
    }
}

fn counted(count: usize, source: Source) -> String {
    let count = count as i64;
    format!("{} {}", number(count), text(source.unit(count)))
}

/// `Aujourd’hui`, `Hier` or `Lundi 21 décembre`.
fn day_name(day: NaiveDate, clock: &Clock) -> String {
    let today = clock.today();
    if day == today {
        text("lgj_today")
    } else if day == today - TimeDelta::days(1) {
        text("lgj_yesterday")
    } else {
        long_day(day)
    }
}

/// Where the detail of `id` is.
pub fn entry_address(address: &Address, guild_id: &str, id: &str) -> String {
    address.to(guild_id, &format!("{ENTRIES_PATH}/{id}"), &[])
}

/// The page of the module of `entry`, with the name of the link.
pub fn module_link(entry: &LogEntry, guild_id: &str) -> Option<String> {
    page_of(&entry.module, &entry.verb).map(|page| link_to(guild_id, page))
}

impl Row {
    fn of(
        entry: &LogEntry,
        address: &Address,
        opened: &str,
        names: &ServerNames,
        clock: &Clock,
    ) -> Self {
        let guild_id = &names.names.guild_id;
        Self {
            id: entry.id.clone(),
            address: entry_address(address, guild_id, &entry.id),
            is_on: entry.id == opened,
            time: clock.time(&entry.at),
            actor: names.author(&entry.actor),
            verb: translated(&entry.verb),
            target: entry.target.as_ref().map(|target| RowTarget {
                kind: target.kind,
                color: color_of(&target.name),
                person: names.person(
                    (target.kind == TargetKind::Member).then_some(target.id.as_str()),
                    &target.name,
                ),
            }),
            detail: entry.detail(&names.names),
            color: color_of(&entry.module),
            module_href: module_link(entry, guild_id),
            module_label: text_with("lgj_open_module", &[("module", &translated(&entry.module))]),
            module: translated(&entry.module),
            channel: names.channel(entry.channel_id.as_deref()),
            is_sensitive: entry.is_sensitive,
            is_undone: false,
        }
    }
}
