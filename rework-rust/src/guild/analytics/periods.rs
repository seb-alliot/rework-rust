//! The days a reading of the statistics is about, as its address asks for
//! them. Every day is a UTC one, written `2026-03-01`: the bot keeps its
//! counters under such keys.
use chrono::{DateTime, Days, NaiveDate, NaiveDateTime, NaiveTime, Utc};
use runique::prelude::serde_json::{Value, json};

use runique::prelude::sea_query::Expr;

use super::Asked;

const KEY: &str = "%Y-%m-%d";
/// A period read in one go, at most: beyond a year the readings by member
/// get heavy for little.
const LONGEST: u64 = 365;
const USUAL_PERIOD: i64 = 30;

pub(super) fn today() -> NaiveDate {
    Utc::now().date_naive()
}

/// The key the counters of `day` are kept under.
pub(super) fn key(day: NaiveDate) -> String {
    day.format(KEY).to_string()
}

pub(super) fn day_of_key(key: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(key, KEY).ok()
}

/// `day` moved by `days`, backwards when negative.
pub(super) fn moved(day: NaiveDate, days: i64) -> NaiveDate {
    let by = Days::new(days.unsigned_abs());
    let moved = if days < 0 {
        day.checked_sub_days(by)
    } else {
        day.checked_add_days(by)
    };
    moved.unwrap_or(day)
}

/// So many days, as the database counts a length of time.
pub(super) fn days_long(days: i64) -> Expr {
    // Here only: at the head of the file its `min` and `max` would hide those
    // of the dates.
    use runique::prelude::sea_query::ExprTrait;

    Expr::val(format!("{days} days")).cast_as("interval")
}

/// The days from `start` to `end`, both included; none when `end` is before.
pub(super) fn days_between(start: NaiveDate, end: NaiveDate) -> i64 {
    (end - start).num_days() + 1
}

/// The whole number a text starts with, as JavaScript's `parseInt` reads it:
/// `12px` is 12, `abc` is nothing.
pub(super) fn whole(text: &str) -> Option<i64> {
    let text = text.trim_start();
    let (sign, digits) = match text.strip_prefix('-') {
        Some(rest) => (-1, rest),
        None => (1, text.strip_prefix('+').unwrap_or(text)),
    };
    let length = digits.bytes().take_while(u8::is_ascii_digit).count();
    let digits = digits.get(..length).filter(|digits| !digits.is_empty())?;
    Some(sign * digits.parse::<i64>().unwrap_or(i64::MAX))
}

/// The number of days `name` asks for, kept between `least` and `most`;
/// `usual` when nothing readable, or zero, is asked.
pub(super) fn days_asked(asked: &Asked, name: &str, usual: i64, least: i64, most: i64) -> i64 {
    asked
        .get(name)
        .and_then(|sent| whole(sent))
        .filter(|days| *days != 0)
        .unwrap_or(usual)
        .clamp(least, most)
}

/// What `name` asks, nothing for an empty value.
pub(super) fn text_asked<'a>(asked: &'a Asked, name: &str) -> Option<&'a str> {
    asked
        .get(name)
        .map(String::as_str)
        .filter(|sent| !sent.is_empty())
}

/// The UTC day of a date as a page sends it: a day, a date and an hour, with
/// or without its offset. Without one, the hour is read as UTC.
pub(super) fn day_of_instant(sent: &str) -> Option<NaiveDate> {
    if let Ok(instant) = DateTime::parse_from_rfc3339(sent) {
        return Some(instant.naive_utc().date());
    }
    ["%Y-%m-%dT%H:%M:%S%.f", "%Y-%m-%dT%H:%M"]
        .iter()
        .find_map(|form| NaiveDateTime::parse_from_str(sent, form).ok())
        .map(|instant| instant.date())
        .or_else(|| day_of_key(sent))
}

/// Every day from `start` to `end`, both included.
pub(super) fn each_day(start: NaiveDate, end: NaiveDate) -> Vec<NaiveDate> {
    start.iter_days().take_while(|day| *day <= end).collect()
}

/// The UTC midnight `day` starts at.
pub(super) fn start_of_day(day: NaiveDate) -> NaiveDateTime {
    day.and_time(NaiveTime::MIN)
}

/// The day a date starts with, whatever hour follows it.
pub(super) fn day_at_head(sent: &str) -> Option<NaiveDate> {
    sent.get(..10).and_then(day_of_key)
}

/// The days a reading covers, and as many days just before, to compare.
pub(super) struct Range {
    pub start: NaiveDate,
    pub end: NaiveDate,
    pub previous_start: NaiveDate,
    pub previous_end: NaiveDate,
    pub days: i64,
}

impl Range {
    /// `startDate` and `endDate` when both can be read, in either order and
    /// a year at most; otherwise the last `period` days, 30 by default.
    pub fn asked(asked: &Asked) -> Self {
        let named = |name: &str| text_asked(asked, name).and_then(day_of_instant);
        let (start, end) = match (named("startDate"), named("endDate")) {
            (Some(one), Some(other)) => {
                let (start, end) = (one.min(other), one.max(other));
                let earliest = end.checked_sub_days(Days::new(LONGEST)).unwrap_or(start);
                (start.max(earliest), end)
            }
            _ => {
                let period = days_asked(asked, "period", USUAL_PERIOD, 1, 365);
                let end = today();
                (moved(end, 1 - period), end)
            }
        };
        let days = days_between(start, end);
        Self {
            start,
            end,
            previous_start: moved(start, -days),
            previous_end: moved(start, -1),
            days,
        }
    }

    /// The keys of the period, and of the one before.
    pub fn keys(&self) -> (String, String) {
        (key(self.start), key(self.end))
    }

    pub fn previous_keys(&self) -> (String, String) {
        (key(self.previous_start), key(self.previous_end))
    }

    /// The instants the period starts and is over at.
    pub fn instants(&self) -> (NaiveDateTime, NaiveDateTime) {
        let over = moved(self.end, 1);
        (start_of_day(self.start), start_of_day(over))
    }

    /// The same for the period before, over when this one starts.
    pub fn previous_instants(&self) -> (NaiveDateTime, NaiveDateTime) {
        (start_of_day(self.previous_start), start_of_day(self.start))
    }

    pub fn shown(&self) -> Value {
        json!({
            "start": key(self.start),
            "end": key(self.end),
            "prevStart": key(self.previous_start),
            "prevEnd": key(self.previous_end),
            "days": self.days,
        })
    }
}
