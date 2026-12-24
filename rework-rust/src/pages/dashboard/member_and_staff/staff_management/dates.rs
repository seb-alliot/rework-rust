//! Dates said by how far they are, and how long things lasted.
use chrono::{Datelike, Months, TimeDelta};
use chrono_tz::Tz;
use runique::prelude::*;

use pages_core::dashboard::shared::writing::translated_texts::{
    date_and_time, day, number, text_with,
};

const MINUTES_PER_HOUR: i64 = 60;
const MONTHS_PER_YEAR: i64 = 12;
const MINUTES_PER_DAY: i64 = 24 * MINUTES_PER_HOUR;
/// Further than that, the date itself.
const FAR: TimeDelta = TimeDelta::days(30);

/// `3 d ago`, `in 2 h`, then the date.
pub fn from_now(date: &DateTime<Utc>, zone: &Tz) -> String {
    let passed = Utc::now() - date;
    if passed.abs() >= FAR {
        return day(date, zone);
    }
    let minutes = passed.num_minutes().abs().max(1);
    let (unit, count) = if minutes < MINUTES_PER_HOUR {
        ("sx_unit_min", minutes)
    } else if minutes < MINUTES_PER_DAY {
        ("sx_unit_hour", rounded(minutes, MINUTES_PER_HOUR))
    } else {
        ("sx_unit_day", rounded(minutes, MINUTES_PER_DAY))
    };
    let distance = text_with(unit, &[("n", &count.to_string())]);
    let name = if passed < TimeDelta::zero() {
        "sx_in"
    } else {
        "sx_ago"
    };
    text_with(name, &[("d", &distance)])
}

/// The date behind it, when it is pointed at.
pub fn precisely(date: &DateTime<Utc>, zone: &Tz) -> String {
    date_and_time(date, zone)
}

/// How long ago it was, down to the next unit: `12 d`, `8 mo 5 d`, `2 yr 3 mo`.
/// Months and years are the ones of the calendar, leap years included.
pub fn tenure(since: &DateTime<Utc>) -> String {
    let now = Utc::now();
    let months = whole_months(since, &now);
    let (large, small) = match months {
        ..1 => (("sx_tenure_days", days_between(since, &now)), None),
        1..MONTHS_PER_YEAR => (
            ("sx_tenure_months", months),
            Some(("sx_tenure_days", days_past_months(since, months, &now))),
        ),
        _ => (
            ("sx_tenure_years", months / MONTHS_PER_YEAR),
            Some(("sx_tenure_months", months % MONTHS_PER_YEAR)),
        ),
    };
    let said = |(unit, count): (&str, i64)| text_with(unit, &[("n", &count.to_string())]);
    match small.filter(|(_, count)| *count > 0) {
        Some(rest) => format!("{} {}", said(large), said(rest)),
        None => said(large),
    }
}

/// The months gone by in full, as the calendar counts them: a month after
/// January 31st is the last day of February.
fn whole_months(from: &DateTime<Utc>, to: &DateTime<Utc>) -> i64 {
    let years = i64::from(to.year() - from.year());
    let apart = years * MONTHS_PER_YEAR + i64::from(to.month()) - i64::from(from.month());
    let reached = months_later(from, apart).is_some_and(|date| date <= *to);
    (apart - i64::from(!reached)).max(0)
}

/// The days left over once the whole months are taken out.
fn days_past_months(from: &DateTime<Utc>, months: i64, to: &DateTime<Utc>) -> i64 {
    months_later(from, months).map_or(0, |date| days_between(&date, to))
}

fn months_later(from: &DateTime<Utc>, months: i64) -> Option<DateTime<Utc>> {
    let count = u32::try_from(months).ok()?;
    from.checked_add_months(Months::new(count))
}

fn days_between(from: &DateTime<Utc>, to: &DateTime<Utc>) -> i64 {
    (*to - *from).num_days().max(0)
}

/// `45 min` of voice, or `12 h`.
pub fn spoken(minutes: i64) -> String {
    let (unit, count) = if minutes < MINUTES_PER_HOUR {
        ("sx_unit_min", minutes)
    } else {
        ("sx_unit_hour", rounded(minutes, MINUTES_PER_HOUR))
    };
    text_with(unit, &[("n", &number(count))])
}

fn rounded(minutes: i64, unit: i64) -> i64 {
    (minutes + unit / 2) / unit
}
