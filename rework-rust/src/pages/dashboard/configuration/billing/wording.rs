//! How the billing writes a price, a day and the state of a subscription.
use chrono::Datelike;
use chrono_tz::Tz;
use runique::{
    prelude::{DateTime, Serialize, Utc},
    translation::current_lang,
};

use pages_core::dashboard::shared::writing::translated_texts::{number, text, text_with};

const MONTHS: [&str; 12] = [
    "janvier",
    "février",
    "mars",
    "avril",
    "mai",
    "juin",
    "juillet",
    "août",
    "septembre",
    "octobre",
    "novembre",
    "décembre",
];

/// From the smallest plan to the largest: a plan before another is under it.
const PLANS: [&str; 5] = ["FREE", "PLUS", "PRO", "ULTIMATE", "CUSTOM"];

/// Where a plan stands among the others; a plan unknown here is under them all.
pub fn rank(plan: &str) -> usize {
    PLANS
        .iter()
        .position(|known| *known == plan)
        .map_or(0, |position| position + 1)
}

fn is_french() -> bool {
    current_lang().code() == "fr"
}

/// `9,99 €`, or `€9.99`.
pub fn price(cents: f64) -> String {
    let written = format!("{:.2}", cents / 100.0);
    let (whole, fraction) = written.split_once('.').unwrap_or((&written, "00"));
    let whole = number(whole.parse().unwrap_or_default());
    if is_french() {
        format!("{whole},{fraction}\u{a0}€")
    } else {
        format!("€{whole}.{fraction}")
    }
}

/// `21 décembre 2026`, or `December 21, 2026`, where the server is.
pub fn long_day(date: &DateTime<Utc>, zone: &Tz) -> String {
    let day = date.with_timezone(zone);
    if is_french() {
        let month = MONTHS[day.month0() as usize];
        format!("{} {month} {}", day.day(), day.year())
    } else {
        day.format("%B %-d, %Y").to_string()
    }
}

/// The state of a subscription in plain words: an administrator of a Discord
/// server needn't know the vocabulary of a payment provider.
#[derive(Serialize)]
pub struct Badge {
    label: String,
    /// `success`, `warning` or `danger`.
    tone: &'static str,
}

/// `None` without a subscription, and for a state Stripe names otherwise.
pub fn badge(status: Option<&str>) -> Option<Badge> {
    let (label, tone) = match status? {
        "active" => ("bill_status_active", "success"),
        "trialing" => ("bill_status_trialing", "success"),
        "past_due" => ("bill_status_past_due", "warning"),
        "unpaid" => ("bill_status_unpaid", "danger"),
        "canceled" => ("bill_status_canceled", "danger"),
        "incomplete" => ("bill_status_incomplete", "warning"),
        "incomplete_expired" => ("bill_status_incomplete_expired", "danger"),
        "paused" => ("bill_status_paused", "warning"),
        _ => return None,
    };
    Some(Badge {
        label: text(label),
        tone,
    })
}

/// When the period paid for ends: the renewal, or the end of the access once
/// cancelling was asked.
pub fn period(end: &DateTime<Utc>, is_cancelled: bool, zone: &Tz) -> String {
    let key = if is_cancelled {
        "bill_cancel_requested"
    } else {
        "bill_next_renewal"
    };
    text_with(key, &[("date", &long_day(end, zone))])
}
