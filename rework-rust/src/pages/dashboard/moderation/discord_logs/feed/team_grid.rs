//! What each one did, by part of the period.
use runique::prelude::*;

use super::{
    address::{Address, Length},
    entries::LogEntry,
    part_names::{full_name_of, heading_of},
    server_names::ServerNames,
};
use guild_discord_logs::journal::activity::Activity;
use tools::writing::{
    clock::{Clock, short_day},
    translated_texts::{number, text_with},
};

/// Of the highest count, from which a cell is written in white.
const STRONG: i64 = 55;

/// As `components/logs/team_grid.html` takes it.
#[derive(Serialize)]
pub struct TeamGrid {
    parts: Vec<String>,
    /// In rem.
    width: usize,
    rows: Vec<TeamRow>,
}

#[derive(Serialize)]
struct TeamRow {
    name: String,
    avatar_url: Option<String>,
    total: String,
    last: String,
    address: String,
    cells: Vec<Cell>,
}

#[derive(Serialize)]
struct Cell {
    count: i64,
    strength: i64,
    is_strong: bool,
    label: String,
    address: String,
}

/// Someone, with their entries, the latest first.
fn by_person(entries: &[LogEntry]) -> Vec<Vec<&LogEntry>> {
    let mut places: HashMap<&str, usize> = HashMap::new();
    let mut people: Vec<Vec<&LogEntry>> = Vec::new();
    for entry in entries {
        let place = *places.entry(entry.person()).or_insert_with(|| {
            people.push(Vec::new());
            people.len() - 1
        });
        people[place].push(entry);
    }
    people.sort_by(|a, b| {
        let name = |entries: &[&LogEntry]| entries.first().map(|entry| entry.actor.name.clone());
        b.len().cmp(&a.len()).then_with(|| name(a).cmp(&name(b)))
    });
    people
}

impl TeamGrid {
    pub fn of(
        entries: &[LogEntry],
        activity: &Activity,
        address: &Address,
        names: &ServerNames,
        clock: &Clock,
    ) -> Self {
        let guild_id = &names.names.guild_id;
        let unit = activity.granularity;
        let buckets = &activity.buckets;
        let people: Vec<(Vec<&LogEntry>, Vec<i64>)> = by_person(entries)
            .into_iter()
            .map(|entries| {
                let counts = buckets.iter().map(|bucket| {
                    let within = |entry: &&&LogEntry| {
                        entry.at >= bucket.part.from && entry.at < bucket.part.to
                    };
                    entries.iter().filter(within).count() as i64
                });
                let counts = counts.collect();
                (entries, counts)
            })
            .collect();
        let highest = people.iter().flat_map(|(_, counts)| counts).max();
        let highest = highest.copied().unwrap_or(0).max(1);

        let rows = people.iter().filter_map(|(entries, counts)| {
            let latest = entries.first()?;
            let person = names.author(&latest.actor);
            let only_them = |day: Option<&str>| {
                address.with(guild_id, |address| {
                    address.is_by_team = false;
                    address.view.who = vec![person.name.clone()];
                    address.view.day = day.map(str::to_string);
                    // All of their history, as far as the page goes.
                    if day.is_none() {
                        address.view.length = Length::Quarter;
                    }
                })
            };
            let cells = buckets.iter().zip(counts).map(|(bucket, count)| Cell {
                count: *count,
                strength: 14 + count * 76 / highest,
                is_strong: count * 100 > highest * STRONG,
                label: text_with(
                    "lgj_team_cell",
                    &[
                        ("name", &person.name),
                        ("when", &full_name_of(&bucket.part, unit, clock)),
                        ("n", &count.to_string()),
                    ],
                ),
                address: only_them(Some(&bucket.key)),
            });
            Some(TeamRow {
                total: number(entries.len() as i64),
                last: short_day(clock.date(&latest.at)),
                address: only_them(None),
                cells: cells.collect(),
                name: person.name.clone(),
                avatar_url: person.avatar_url.clone(),
            })
        });
        Self {
            rows: rows.collect(),
            width: (buckets.len() * 3 + 24).max(44),
            parts: buckets
                .iter()
                .map(|bucket| heading_of(&bucket.part, unit, clock))
                .collect(),
        }
    }
}
