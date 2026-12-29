//! Dates as the views of Analytics write them, where the server is.
use runique::chrono::{DateTime, Utc};
use runique::chrono_tz::Tz;
use runique::translation::current_lang;

use super::chart_card::day_and_month;

/// The instant an ISO text gives.
pub fn instant(iso: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(iso)
        .ok()
        .map(|date| date.with_timezone(&Utc))
}

/// `21 déc. 2026`, or `Dec 21, 2026`.
pub fn written_day(date: &DateTime<Utc>, zone: &Tz) -> String {
    let local = date.with_timezone(zone);
    let day = day_and_month(&local.format("%Y-%m-%d").to_string());
    let year = local.format("%Y");
    if current_lang().code() == "fr" {
        format!("{day} {year}")
    } else {
        format!("{day}, {year}")
    }
}

/// The whole days from `from` to `to`, rounded; never under 0.
pub fn days_between(from: &DateTime<Utc>, to: &DateTime<Utc>) -> f64 {
    ((*to - *from).num_seconds() as f64 / 86_400.0)
        .round()
        .max(0.0)
}

/// `21 déc. 18:30`, or `Dec 21 18:30`, where the server is.
pub fn written_moment(date: &DateTime<Utc>, zone: &Tz) -> String {
    let local = date.with_timezone(zone);
    format!(
        "{} {}",
        day_and_month(&local.format("%Y-%m-%d").to_string()),
        local.format("%H:%M")
    )
}
