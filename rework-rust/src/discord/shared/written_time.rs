//! A moment a member writes: a delay, a date on the clocks of the server, or a Unix
//! timestamp (`parseDateTimeOrDuration` of `transcript.ts`).
use runique::chrono::{Datelike, TimeDelta};
use runique::chrono_tz::Tz;
use runique::prelude::{DateTime, NaiveDate, NaiveDateTime};

use base_scheduling::calendar::instant_at;

/// The days, their dashes made slashes.
const DAYS: [&str; 2] = ["%d/%m/%Y", "%Y/%m/%d"];
const HOURS: [&str; 6] = [
    "/%H:%M",
    "/%H:%M:%S",
    " %H:%M",
    " %H:%M:%S",
    "T%H:%M",
    "T%H:%M:%S",
];
/// A longer number is in milliseconds.
const LONGEST_IN_SECONDS: usize = 11;

/// What a delay counts from now.
#[derive(Clone, Copy)]
pub enum Delay {
    Ahead,
    Ago,
}

/// `None` for what isn't a time, or a day that doesn't exist.
pub fn read(written: &str, zone: Tz, now: NaiveDateTime, way: Delay) -> Option<NaiveDateTime> {
    let written = written.trim();
    if let Some(delay) = delay(written) {
        return match way {
            Delay::Ahead => now.checked_add_signed(delay),
            Delay::Ago => now.checked_sub_signed(delay),
        };
    }
    if !written.is_empty() && written.bytes().all(|byte| byte.is_ascii_digit()) {
        let number: i64 = written.parse().ok()?;
        let moment = if written.len() <= LONGEST_IN_SECONDS {
            DateTime::from_timestamp(number, 0)
        } else {
            DateTime::from_timestamp_millis(number)
        };
        return moment.map(|moment| moment.naive_utc());
    }
    on_the_clock(written)
        .map(|there| instant_at(zone, there))
        .or_else(|| in_its_own_zone(written))
}

/// `2026-08-20T21:00:00+02:00`, or `2026-08-20T21:00Z`.
fn in_its_own_zone(written: &str) -> Option<NaiveDateTime> {
    match DateTime::parse_from_rfc3339(written) {
        Ok(moment) => Some(moment.naive_utc()),
        Err(_) => NaiveDateTime::parse_from_str(written, "%Y-%m-%dT%H:%MZ").ok(),
    }
}

/// `15m`, `2h`, `1 jour`. An `s` is a week, not a second, as in the TypeScript bot.
fn delay(written: &str) -> Option<TimeDelta> {
    let written = written.to_lowercase();
    let unit = written.trim_start_matches(|letter: char| letter.is_ascii_digit());
    let number = &written[..written.len() - unit.len()];
    let number: i64 = number.parse().ok()?;
    match unit.trim_start() {
        "m" | "min" => TimeDelta::try_minutes(number),
        "h" | "heure" | "heures" => TimeDelta::try_hours(number),
        "d" | "j" | "jour" | "jours" => TimeDelta::try_days(number),
        "w" | "s" | "semaine" | "semaines" => TimeDelta::try_weeks(number),
        _ => None,
    }
}

/// `20/08/2026-21:00`, `20-08-2026 21:00`, `2026-08-20T21:00`, or the day alone.
fn on_the_clock(written: &str) -> Option<NaiveDateTime> {
    let written = written.replace('-', "/");
    let day = DAYS
        .iter()
        .find_map(|day| NaiveDate::parse_from_str(&written, day).ok())
        .and_then(|day| day.and_hms_opt(0, 0, 0));
    let read = day.or_else(|| {
        let mut forms = DAYS
            .iter()
            .flat_map(|day| HOURS.iter().map(move |hour| format!("{day}{hour}")));
        forms.find_map(|form| NaiveDateTime::parse_from_str(&written, &form).ok())
    });
    // A year of two digits isn't one of the first century.
    read.filter(|read| read.year() >= 1000)
}
