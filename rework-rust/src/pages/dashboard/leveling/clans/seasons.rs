//! The season under way, and when the next ones start by themselves.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::{Asked, answer::Overview, next_season, season_badge};
use crate::pages::dashboard::shared::translated_texts::{Texts, texts};

/// What `seasons.js` says: the time left, the dates, and why they are refused.
const DRAWN: &[&str] = &[
    "clan_err_end_before_start",
    "clan_err_invalid_dates",
    "clan_season_end_label",
    "clan_season_ended",
    "clan_season_ends_in",
    "clan_season_start_label",
    "clan_season_unplanned",
];

#[derive(Serialize)]
pub struct Seasons {
    season: String,
    next_season: Asked,
    /// Instants, empty for a season nobody planned.
    starts_at: String,
    ends_at: String,
    /// Both dates are saved: the seasons then follow one another.
    is_planned: bool,
    /// What forgets the planning.
    unplanned: Value,
    drawn: Texts,
}

pub fn load(overview: &Overview) -> Seasons {
    let starts_at = overview.clan_season_starts_at.clone().unwrap_or_default();
    let ends_at = overview.clan_season_ends_at.clone().unwrap_or_default();
    Seasons {
        season: season_badge(overview),
        next_season: next_season(),
        is_planned: !starts_at.is_empty() && !ends_at.is_empty(),
        starts_at,
        ends_at,
        unplanned: json!({ "clanSeasonStartsAt": null, "clanSeasonEndsAt": null }),
        drawn: texts(DRAWN),
    }
}
