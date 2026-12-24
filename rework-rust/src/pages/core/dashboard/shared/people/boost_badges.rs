//! The badge of who boosts the server, which changes with how long they do.
use chrono::Datelike;
use runique::prelude::*;

use crate::dashboard::shared::writing::translated_texts::text_with;

/// How long someone boosts the server before their badge changes, in months.
const BADGE_MONTHS: [i32; 9] = [1, 2, 3, 6, 9, 12, 15, 18, 24];

/// As `components/data/booster_badge.html` takes it.
#[derive(Clone, Serialize)]
pub struct BoostBadge {
    step: usize,
    title: String,
}

impl BoostBadge {
    /// As `boostBadge` of `packages/contracts/src/types/boosts.ts`.
    pub fn since(date: DateTime<Utc>) -> Self {
        let now = Utc::now();
        let elapsed = (now.year() - date.year()) * 12 + now.month() as i32 - date.month() as i32;
        let months = (elapsed - i32::from(now.day() < date.day())).max(0);
        let reached = BADGE_MONTHS
            .iter()
            .filter(|asked| **asked <= months.max(1))
            .count();
        let title = text_with(
            "boost_badge_title",
            &[
                ("date", &date.format("%d/%m/%Y").to_string()),
                ("months", &months.to_string()),
            ],
        );
        let next = BADGE_MONTHS.get(reached).map(|months| {
            let next = text_with("boost_badge_next", &[("months", &months.to_string())]);
            format!("\n{next}")
        });
        Self {
            step: reached - 1,
            title: title + &next.unwrap_or_default(),
        }
    }
}
