//! How the days and the hours are named under a curve.
use runique::translation::current_lang;

use crate::drawing::time_series::Step;
use pages_core::dashboard::shared::writing::translated_texts::{short_day, text_with};

/// `14 h`, or `21/12 14 h` over several days.
pub(super) fn hour_label(key: &str, days: u32) -> String {
    let (day, hour) = key.split_once(' ').unwrap_or((key, "0"));
    let hour = format!("{} h", hour.parse::<u32>().unwrap_or_default());
    if days > 1 {
        format!("{} {hour}", short_day(day))
    } else {
        hour
    }
}

const MONTHS_FR: [&str; 12] = [
    "janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.",
    "déc.",
];

const MONTHS_EN: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// `3 déc.`, or `Dec 3` in English.
pub fn day_and_month(key: &str) -> String {
    let day: u32 = key.get(8..10).and_then(|day| day.parse().ok()).unwrap_or(1);
    let month: usize = key
        .get(5..7)
        .and_then(|month| month.parse().ok())
        .unwrap_or(1);
    if current_lang().code() == "fr" {
        format!("{day} {}", MONTHS_FR[month.clamp(1, 12) - 1])
    } else {
        format!("{} {day}", MONTHS_EN[month.clamp(1, 12) - 1])
    }
}

pub(super) fn bucket_label(key: &str, step: Step) -> String {
    match step {
        Step::Week => text_with("anx_week_of", &[("date", &short_day(key))]),
        Step::Month => {
            let month: usize = key
                .get(5..7)
                .and_then(|month| month.parse().ok())
                .unwrap_or(1);
            let year = key.get(2..4).unwrap_or_default();
            let names = if current_lang().code() == "fr" {
                MONTHS_FR
            } else {
                MONTHS_EN
            };
            format!("{} {year}", names[month.clamp(1, 12) - 1])
        }
        _ => short_day(key),
    }
}
