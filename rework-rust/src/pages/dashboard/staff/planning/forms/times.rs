//! When a new item is, in its whole form: a day of the week, a start and a length.
//! `times.js` changes them.
use runique::{
    chrono::{Datelike, NaiveDate, TimeDelta},
    prelude::*,
};

use crate::clock::{Clock, length, monday_of, short_day, short_weekday};

#[derive(Serialize)]
pub(super) struct Times {
    /// As they are sent.
    start: String,
    end: String,
    time: String,
    length: String,
    days: Vec<Day>,
}

#[derive(Serialize)]
struct Day {
    /// `2026-12-21`
    value: NaiveDate,
    /// `Lun`
    name: String,
    number: u32,
    picked: bool,
}

impl Times {
    pub(super) fn of(clock: &Clock, start: &DateTime<Utc>, end: &DateTime<Utc>) -> Self {
        let at = clock.date(start);
        let monday = monday_of(at);
        let days = (0..7).map(|day| {
            let day = monday + TimeDelta::days(day);
            Day {
                value: day,
                name: short_weekday(day).trim_end_matches('.').to_owned(),
                number: day.day(),
                picked: day == at,
            }
        });
        Self {
            start: clock.field(start),
            end: clock.field(end),
            time: clock.time(start),
            length: length((*end - *start).num_minutes()),
            days: days.collect(),
        }
    }
}

/// `Lun. 21 déc. · 18:00 – 19:00`; without `end`, only the start.
pub(super) fn subtitle(
    clock: &Clock,
    start: &DateTime<Utc>,
    end: Option<&DateTime<Utc>>,
) -> String {
    let day = clock.date(start);
    let day = format!("{} {}", short_weekday(day), short_day(day));
    let time = clock.time(start);
    match end {
        Some(end) => format!("{day} · {time} – {}", clock.time(end)),
        None => format!("{day} · {time}"),
    }
}
