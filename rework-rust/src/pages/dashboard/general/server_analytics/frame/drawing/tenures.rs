//! The parts of a whole, each with how worrying it is: departures by tenure, accounts by age.
use runique::prelude::*;

use super::{chart_card::written_number, parts::share_of};

#[derive(Serialize)]
pub struct Tenure {
    pub label: String,
    /// The count and its share: `12 (40%)`.
    pub value: String,
    pub percent: i64,
    /// How worrying: `high`, `mid` or `low`.
    pub level: &'static str,
}

/// Each part with its share of the whole, rounded; nothing out of nothing.
pub fn split(parts: Vec<(String, f64, &'static str)>) -> Vec<Tenure> {
    let total: f64 = parts.iter().map(|(_, count, _)| count).sum();
    if total == 0.0 {
        return Vec::new();
    }
    parts
        .into_iter()
        .map(|(label, count, level)| {
            let percent = share_of(count, total).round() as i64;
            Tenure {
                label,
                value: format!("{} ({percent}%)", written_number(count)),
                percent,
                level,
            }
        })
        .collect()
}
