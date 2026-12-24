//! The blocks answered together, at `/home-widgets`: levels, tickets,
//! events, tasks of the staff… A block whose section is closed or late shows `-`.
mod community;
mod news;
mod sections;
mod staff_and_server;

use chrono_tz::Tz;
use runique::prelude::*;

use crate::{
    cards::{CardLink, Line, Part, or_dash, short_number},
    layout::Item,
};
use pages_core::dashboard::shared::writing::{
    local_dates::{LocalDate, Written},
    translated_texts::text_with,
};

pub use news::{Changelog, news};
pub use sections::Sections;

/// The blocks of this kind, and the name of their section.
const SECTIONS: [(&str, &str); 14] = [
    ("leveling", "leveling"),
    ("invites", "invites"),
    ("economy", "economy"),
    ("tickets", "tickets"),
    ("events", "events"),
    ("polls", "polls"),
    ("serverInfo", "serverInfo"),
    ("quickGuide", "quickGuide"),
    ("botHosting", "hosting"),
    ("pulse", "pulse"),
    ("shield", "shield"),
    ("myTasks", "myTasks"),
    ("boosts", "boosts"),
    ("climate", "climate"),
];

/// Where to ask for what `items` show; `None` when none of them is of this kind.
pub fn path_for(items: &[Item]) -> Option<String> {
    let sections: Vec<&str> = SECTIONS
        .iter()
        .filter(|(id, _)| items.iter().any(|item| item.id == *id))
        .map(|(_, section)| *section)
        .collect();
    (!sections.is_empty()).then(|| format!("/home-widgets?sections={}", sections.join(",")))
}

/// What a block says besides its section.
pub struct Around<'a> {
    pub guild_id: &'a str,
    pub guild_name: &'a str,
    /// Counted by the statistics, when they were asked for.
    pub members: Option<i64>,
    pub zone: &'a Tz,
}

/// `35%`, without needless decimals.
fn share(value: Option<f64>) -> String {
    or_dash(value.map(|value| format!("{value}%")))
}

fn count(value: Option<i64>) -> String {
    or_dash(value.map(short_number))
}

fn text_with_count(name: &str, count: i64) -> String {
    text_with(name, &[("n", &count.to_string())])
}

impl Around<'_> {
    fn link(&self, path: &str, name: &str) -> Option<CardLink> {
        CardLink::to(self.guild_id, path, name)
    }

    fn moment(&self, date: &DateTime<Utc>) -> LocalDate {
        LocalDate::of(date, Written::Moment, self.zone)
    }
}

/// Lines without a title of their own.
fn listed(lines: Vec<Line>) -> Vec<Part> {
    if lines.is_empty() {
        return Vec::new();
    }
    vec![Part { title: None, lines }]
}
