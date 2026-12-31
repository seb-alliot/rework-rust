//! A meeting or a call planned several times: the hour stays the same.
use runique::{
    chrono::{Datelike, Months, NaiveDateTime, TimeDelta},
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use form_shared::settings_parts::field_text;

pub const FIELDS: [&str; 2] = ["repeat", "times"];
/// Each one makes its event on Discord.
pub const MOST_TIMES: u8 = 12;
/// What a field `datetime-local` holds.
const WRITTEN: &str = "%Y-%m-%dT%H:%M";
const LEAST_TIMES: u8 = 2;

/// How many are asked for.
pub fn times(form: &Forms) -> u8 {
    if field_text(form, "repeat").is_empty() {
        return 1;
    }
    let times = field_text(form, "times").parse().unwrap_or(LEAST_TIMES);
    times.clamp(LEAST_TIMES, MOST_TIMES)
}

/// The moment of the field `name`, at its `index`th occurrence; `null` when it is empty.
pub fn time_sent(
    form: &Forms,
    name: &str,
    index: u8,
    instant: &impl Fn(NaiveDateTime) -> DateTime<Utc>,
) -> Value {
    let time = NaiveDateTime::parse_from_str(field_text(form, name), WRITTEN).ok();
    json!(time.map(|time| instant(moved(form, time, index))))
}

fn moved(form: &Forms, time: NaiveDateTime, index: u8) -> NaiveDateTime {
    let days = match field_text(form, "repeat") {
        "weekly" => 7,
        "biweekly" => 14,
        "monthly" => return in_months(time, index),
        _ => 0,
    };
    time + TimeDelta::days(days * i64::from(index))
}

/// The 31st of a month without one is in the next, as the browser counted it.
fn in_months(time: NaiveDateTime, count: u8) -> NaiveDateTime {
    let days = TimeDelta::days(i64::from(time.day0()));
    let first = time - days;
    let first = first.checked_add_months(Months::new(count.into()));
    first.map_or(time, |first| first + days)
}
