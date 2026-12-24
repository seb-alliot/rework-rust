//! How a figure, a rate or a change is written.
use pages_core::dashboard::shared::writing::translated_texts::{about_minutes, decimal};

/// Under it, a change is none.
pub(super) const SMALLEST_CHANGE: f64 = 0.05;

/// As a number is written in Analytics: `1 234,5`.
pub fn written_number(value: f64) -> String {
    decimal(value, 3)
}

pub fn written_ratio(value: f64) -> String {
    decimal((value * 10.0).round() / 10.0, 1)
}

pub fn written_minutes(value: f64) -> String {
    about_minutes(value)
}

/// `(value - previous) / previous` in percent; `None` when it started from nothing.
pub fn relative_delta(value: f64, previous: f64) -> Option<f64> {
    if previous == 0.0 {
        return (value == 0.0).then_some(0.0);
    }
    Some((value - previous) / previous * 100.0)
}

pub(super) fn ratio(part: f64, whole: f64) -> f64 {
    if whole > 0.0 {
        (part / whole * 10.0).round() / 10.0
    } else {
        0.0
    }
}

pub(super) fn signed_number(value: f64) -> String {
    let sign = if value > 0.0 { "+" } else { "" };
    format!("{sign}{}", written_number(value))
}
