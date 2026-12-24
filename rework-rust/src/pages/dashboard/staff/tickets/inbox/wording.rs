//! How the inbox words a duration, a status or a date.
use chrono_tz::Tz;
use runique::prelude::*;

use super::DISCORD_IMAGES;
use page_planning::clock::short_day;
use pages_core::dashboard::shared::writing::translated_texts::{text, text_with};

/// `5 min`, `3 h`, `2 j`, as `TicketProperties` writes it.
pub(super) fn span(milliseconds: i64) -> String {
    let minutes = (milliseconds.abs() as f64 / 60_000.0).round() as i64;
    if minutes < 60 {
        return text_with("th_min", &[("count", &minutes.max(1).to_string())]);
    }
    let hours = (minutes as f64 / 60.0).round() as i64;
    if hours < 48 {
        text_with("th_hours", &[("count", &hours.to_string())])
    } else {
        text_with(
            "th_days",
            &[("count", &((hours as f64 / 24.0).round() as i64).to_string())],
        )
    }
}

/// How long a line has waited, as `TicketInboxList` writes it.
pub(super) fn age(at: Option<DateTime<Utc>>) -> String {
    let Some(at) = at else {
        return String::new();
    };
    let minutes = (((Utc::now() - at).num_milliseconds() as f64) / 60_000.0)
        .round()
        .max(0.0) as i64;
    if minutes < 1 {
        return text("th_now");
    }
    if minutes < 60 {
        return text_with("th_min", &[("count", &minutes.to_string())]);
    }
    let hours = (minutes as f64 / 60.0).round() as i64;
    if hours < 48 {
        text_with("th_hours", &[("count", &hours.to_string())])
    } else {
        text_with(
            "th_days",
            &[("count", &((hours as f64 / 24.0).round() as i64).to_string())],
        )
    }
}

pub(super) fn counted_tickets(count: usize) -> String {
    let key = if count == 1 {
        "tkt2_count_one"
    } else {
        "tkt2_count_other"
    };
    text_with(key, &[("count", &count.to_string())])
}

pub fn status_label(status: &str) -> String {
    let key = match status {
        "PENDING" => "e1_tickets_status_pending",
        "QUEUED" => "e1_tickets_status_queued",
        "OPEN" => "e1_tickets_status_open",
        "CLAIMED" => "e1_tickets_status_claimed",
        "CLOSED" => "e1_tickets_status_closed",
        "ARCHIVED" => "e1_tickets_status_archived",
        "REJECTED" => "e1_tickets_status_rejected",
        "ORPHANED" => "e1_tickets_status_orphaned",
        other => return other.to_string(),
    };
    text(key)
}

/// The colour of a status, the same for its dot, its pill and its badge.
pub(super) fn tone_of(status: &str) -> &'static str {
    match status {
        "OPEN" => "ok",
        "CLAIMED" => "warn",
        "PENDING" | "QUEUED" => "info",
        "CLOSED" | "REJECTED" => "bad",
        "ORPHANED" => "lost",
        _ => "off",
    }
}

pub(super) fn initial(name: &str) -> String {
    name.chars()
        .next()
        .map_or_else(|| "?".to_string(), |first| first.to_uppercase().collect())
}

pub(super) fn default_avatar(id: &str) -> String {
    let index = id.parse::<u64>().map_or(0, |id| (id >> 22) % 6);
    format!("{DISCORD_IMAGES}embed/avatars/{index}.png")
}

/// `21 déc. 2026`, or `Dec 21, 2026`.
pub(super) fn full_day(at: &DateTime<Utc>, zone: &Tz) -> String {
    let date = at.with_timezone(zone).date_naive();
    let shown = short_day(date);
    if shown
        .chars()
        .next()
        .is_some_and(|first| first.is_ascii_digit())
    {
        format!("{shown} {}", date.format("%Y"))
    } else {
        format!("{shown}, {}", date.format("%Y"))
    }
}
