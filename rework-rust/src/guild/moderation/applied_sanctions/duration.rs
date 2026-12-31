//! How long a sanction lasts, as the staff writes it and as the bot says it.
// Bot: sanctionDuration.ts, and `formatDurationFr` of sanctionService.ts.
use runique::{chrono::TimeDelta, prelude::*, regex::Regex, translation::Lang};

use crate::bot_texts::said;

const SECOND: f64 = 1_000.0;
const MINUTE: f64 = 60.0 * SECOND;
const HOUR: f64 = 60.0 * MINUTE;
const DAY: f64 = 24.0 * HOUR;
/// A sanction doesn't follow the calendar.
const MONTH: f64 = 30.0 * DAY;
const YEAR: f64 = 365.0 * DAY;

/// The record keeps the seconds in a column this large: 68 years.
const LONGEST: f64 = i32::MAX as f64 * SECOND;

/// A number and its unit.
static PART: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"([0-9]+(?:\.[0-9]+)?)\s*([a-z]+)").expect("the pattern is written here")
});

fn unit(name: &str) -> Option<f64> {
    Some(match name {
        "s" | "sec" | "secs" | "seconde" | "secondes" | "second" | "seconds" => SECOND,
        "m" | "min" | "mins" | "minute" | "minutes" => MINUTE,
        "h" | "heure" | "heures" | "hour" | "hours" => HOUR,
        "d" | "j" | "jour" | "jours" | "day" | "days" => DAY,
        "w" | "semaine" | "semaines" | "week" | "weeks" => 7.0 * DAY,
        "mo" | "mois" | "month" | "months" => MONTH,
        "y" | "an" | "ans" | "year" | "years" => YEAR,
        _ => return None,
    })
}

/// `30m`, `1j 12h`, `1,5 semaine`: all the parts together, a second at least. `None` for
/// a unit that doesn't exist, or longer than the record can keep.
pub fn read(written: &str) -> Option<TimeDelta> {
    let written = written.to_lowercase().replace(',', ".");
    let mut total = 0.0;
    for part in PART.captures_iter(&written) {
        let value: f64 = part[1].parse().ok()?;
        if value <= 0.0 {
            return None;
        }
        total += (value * unit(&part[2])?).round();
    }
    (SECOND..=LONGEST)
        .contains(&total)
        .then(|| TimeDelta::milliseconds(total as i64))
}

/// `2 jours 3 heures`; the seconds only when there is nothing longer.
pub fn in_full(lasts: TimeDelta, lang: Lang) -> String {
    let seconds = lasts.num_seconds().max(1);
    let part = |count: i64, unit: &str| {
        let number = if count > 1 { "many" } else { "one" };
        let key = format!("y5_sanctionService_{unit}_{number}");
        said(lang, &key, &[("count", &count.to_string())])
    };
    let parts: Vec<String> = [
        (seconds / 86_400, "day"),
        (seconds % 86_400 / 3_600, "hour"),
        (seconds % 3_600 / 60, "minute"),
    ]
    .into_iter()
    .filter(|(count, _)| *count > 0)
    .map(|(count, unit)| part(count, unit))
    .collect();
    if parts.is_empty() {
        part(seconds, "second")
    } else {
        parts.join(" ")
    }
}
