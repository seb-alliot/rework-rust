//! Dates as `Profile.svelte` says them.
use chrono::Datelike;
use chrono_tz::Tz;
use runique::prelude::*;

use pages_core::dashboard::shared::writing::translated_texts::{day, text, text_with};

const MONTHS_PER_YEAR: i32 = 12;
const MINUTES_PER_HOUR: i64 = 60;
const HOURS_PER_DAY: i64 = 24;

/// The day, or a dash for a date the bot doesn't have.
pub fn day_or_dash(date: Option<&DateTime<Utc>>, zone: &Tz) -> String {
    date.map_or_else(|| "-".to_string(), |date| day(date, zone))
}

/// `2 an(s), 3 mois` since `date`, by the months of the calendar; in days
/// under a month.
pub fn time_since(date: Option<&DateTime<Utc>>, zone: &Tz) -> String {
    let Some(date) = date else {
        return text("pf_unknown");
    };
    let now = Utc::now();
    let (from, to) = (date.with_timezone(zone), now.with_timezone(zone));
    let mut years = to.year() - from.year();
    let mut months = to.month() as i32 - from.month() as i32;
    if months < 0 {
        years -= 1;
        months += MONTHS_PER_YEAR;
    }
    let said = |name: &str, count: i64| text_with(name, &[("n", &count.to_string())]);
    let mut parts = Vec::new();
    if years > 0 {
        parts.push(said("pf_years", i64::from(years)));
    }
    if months > 0 {
        parts.push(said("pf_months", i64::from(months)));
    }
    if !parts.is_empty() {
        return parts.join(", ");
    }
    match (now - date).num_days() {
        ..=0 => text("pf_today"),
        days => said("pf_days_short", days),
    }
}

/// `Il y a 5 min`, `Hier`, `Il y a 3 jours`.
pub fn last_seen(date: Option<&DateTime<Utc>>) -> String {
    let Some(date) = date else {
        return text("pf_never");
    };
    let minutes = (Utc::now() - date).num_minutes();
    let hours = minutes.div_euclid(MINUTES_PER_HOUR);
    let days = hours.div_euclid(HOURS_PER_DAY);
    let said = |name: &str, count: i64| text_with(name, &[("n", &count.to_string())]);
    if minutes < 1 {
        text("home_rel_now")
    } else if minutes < MINUTES_PER_HOUR {
        said("pf_ago_min", minutes)
    } else if hours < HOURS_PER_DAY {
        said("pf_ago_hours", hours)
    } else if days == 1 {
        text("home_rel_yesterday")
    } else {
        said("pf_ago_days", days)
    }
}
