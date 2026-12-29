//! The season under way, and when the next ones start by themselves.
use runique::chrono_tz::Tz;
use runique::{http::request::Request as Page, prelude::*};

use super::{Asked, answer::Overview, next_season, season_badge};
use guild_clans::formulaires::SeasonPlan;
use tools::writing::{kept_texts::kept_texts, translated_texts::Texts};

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
    form: SeasonPlan,
    season: String,
    next_season: Asked,
    /// Instants, empty for a season nobody planned.
    starts_at: String,
    ends_at: String,
    /// Both dates are saved: the seasons then follow one another.
    is_planned: bool,
    /// On the clock of the server: `seasons.js` writes them on that of the member.
    start: Moment,
    end: Moment,
    drawn: &'static Texts,
}

/// An instant as the fields of a date and of a time hold it.
#[derive(Serialize)]
struct Moment {
    date: String,
    time: String,
}

impl Moment {
    /// Empty, at midnight, for no instant.
    fn of(instant: &str, zone: &Tz) -> Self {
        let instant = DateTime::parse_from_rfc3339(instant).ok();
        let local = instant.map(|instant| instant.with_timezone(zone));
        let written = |form: &str| local.map(|local| local.format(form).to_string());
        Self {
            date: written("%Y-%m-%d").unwrap_or_default(),
            time: written("%H:%M").unwrap_or_else(|| "00:00".to_string()),
        }
    }
}

pub fn load(overview: &Overview, zone: &Tz, request: &Page) -> Seasons {
    let starts_at = overview.clan_season_starts_at.clone().unwrap_or_default();
    let ends_at = overview.clan_season_ends_at.clone().unwrap_or_default();
    Seasons {
        form: request.form(SeasonPlan::NAME),
        start: Moment::of(&starts_at, zone),
        end: Moment::of(&ends_at, zone),
        season: season_badge(overview),
        next_season: next_season(),
        is_planned: !starts_at.is_empty() && !ends_at.is_empty(),
        starts_at,
        ends_at,
        drawn: kept_texts(DRAWN),
    }
}
