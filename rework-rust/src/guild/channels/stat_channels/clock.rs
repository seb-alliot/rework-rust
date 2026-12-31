//! What a name shows of the time: the day, the hour, and how long until a date
//! (`counterPlaceholders.ts`).
use runique::{
    chrono::{DateTime, Datelike, NaiveDateTime, TimeDelta, TimeZone},
    chrono_tz::Tz,
    translation::Lang,
};

use crate::words::put;
use base_writing::sent_values::date_in;

const FRENCH_MONTHS: [&str; 12] = [
    "janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.",
    "déc.",
];
const ENGLISH_MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sept", "Oct", "Nov", "Dec",
];

pub struct Clock {
    /// In UTC.
    pub now: NaiveDateTime,
    /// That of the server.
    pub zone: Tz,
    pub lang: Lang,
}

impl Clock {
    /// `text` with `{date}`, `{heure}` and `{rebours:…}` replaced, and their English names.
    pub fn put_time(&self, text: &str) -> String {
        let here = self.zone.from_utc_datetime(&self.now);
        let months = if self.lang == Lang::Fr {
            FRENCH_MONTHS
        } else {
            ENGLISH_MONTHS
        };
        let day = format!("{} {}", here.day(), months[here.month0() as usize]);
        let hour = here.format("%H:%M").to_string();
        let text = put(self.put_countdowns(text), &["{date}"], &day);
        put(text, &["{heure}", "{time}"], &hour)
    }

    fn put_countdowns(&self, text: &str) -> String {
        let mut written = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(at) = rest.find('{') {
            let (before, marked) = rest.split_at(at);
            written.push_str(before);
            if let Some((left, after)) = self.countdown_at(marked) {
                written.push_str(&left);
                rest = after;
            } else {
                // What isn't a date stays as it was written.
                written.push('{');
                rest = &marked[1..];
            }
        }
        written.push_str(rest);
        written
    }

    /// The countdown `marked` starts with, and what follows it.
    fn countdown_at<'a>(&self, marked: &'a str) -> Option<(String, &'a str)> {
        let asked = marked
            .strip_prefix("{rebours:")
            .or_else(|| marked.strip_prefix("{countdown:"))?;
        let (moment, after) = asked.split_once('}')?;
        let left = moment_in(moment.trim())? - self.now;
        Some((countdown(left, self.lang), after))
    }
}

/// The page gives `2026-12-31T20:00Z` as an example: without its seconds, `date_in` doesn't
/// read a date that tells its time zone.
fn moment_in(text: &str) -> Option<NaiveDateTime> {
    date_in(text).or_else(|| {
        let moment = DateTime::parse_from_str(text, "%Y-%m-%dT%H:%M%#z").ok()?;
        Some(moment.naive_utc())
    })
}

/// `2j 4h`, `3h 20m` or `12m`, the minute begun counted whole; `0m` once it is over.
fn countdown(left: TimeDelta, lang: Lang) -> String {
    const MINUTE: i64 = 60_000;

    let left = left.num_milliseconds();
    let minutes = if left > 0 {
        (left + MINUTE - 1) / MINUTE
    } else {
        0
    };
    let (days, hours) = (minutes / 1440, minutes % 1440 / 60);
    if days > 0 {
        let day = if lang == Lang::Fr { 'j' } else { 'd' };
        format!("{days}{day} {hours}h")
    } else if hours > 0 {
        format!("{hours}h {}m", minutes % 60)
    } else {
        format!("{minutes}m")
    }
}
