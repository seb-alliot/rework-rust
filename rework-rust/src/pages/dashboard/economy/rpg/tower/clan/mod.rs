//! The tower of the clans: open some days a week, each clan climbs it on its own
//! side, and what they reach pays the clan. The bot keeps what isn't sent.
mod rules_and_rewards;
mod saved;

use runique::prelude::*;

use super::{
    leaderboards::{Line, floor},
    overview::Tile,
};
use crate::Known;
use tools::writing::translated_texts::{day_and_time, text, text_with};

pub use rules_and_rewards::{ClanRewards, ClanRules};
pub use saved::ClanTower;

#[derive(Serialize)]
pub struct ClanOverview<'a> {
    is_missing_clans: bool,
    figures: Vec<Tile>,
    last: Option<Awards<'a>>,
}

#[derive(Serialize)]
pub struct ClanBoard<'a> {
    is_missing_clans: bool,
    description: String,
    is_open: bool,
    ranks: Vec<Line<'a>>,
    last: Option<Awards<'a>>,
}

/// What the last week paid.
#[derive(Serialize)]
struct Awards<'a> {
    title: String,
    ranks: Vec<Line<'a>>,
}

impl<'a> ClanOverview<'a> {
    pub fn of(clan: &'a ClanTower, known: &Known) -> Self {
        let week = clan.current.as_ref();
        let first = week.and_then(|week| week.standings.first());
        let none = || "–".to_owned();
        let end = week.map(|week| day_and_time(&week.ends_at, &known.zone));
        let note = if end.is_some() {
            text("eco_clan_tower_kpi_until")
        } else {
            clan.next(known)
        };
        let clans = week.map_or(0, |week| week.standings.len());
        Self {
            is_missing_clans: !clan.clans_enabled,
            figures: vec![
                Tile::of(
                    "eco_clan_tower_current_title",
                    end.unwrap_or_else(none),
                    "clock",
                )
                .noted(note),
                Tile::of("eco_clan_tower_kpi_clans", clans.to_string(), "users"),
                Tile::of(
                    "eco_clan_tower_kpi_leader",
                    first.map_or_else(none, |first| first.name.clone()),
                    "crown",
                )
                .noted(first.map(|first| floor(first.floors)).unwrap_or_default()),
            ],
            last: clan.awards(known),
        }
    }
}

impl<'a> ClanBoard<'a> {
    pub fn of(clan: &'a ClanTower, known: &Known) -> Self {
        let week = clan.current.as_ref();
        let standings = week.map(|week| week.standings.as_slice());
        let standings = standings.unwrap_or_default();
        let top = standings.first().map_or(1, |first| first.floors);
        Self {
            is_missing_clans: !clan.clans_enabled,
            description: match week {
                Some(week) => text_with(
                    "eco_clan_tower_current_until",
                    &[("end", &day_and_time(&week.ends_at, &known.zone))],
                ),
                None => clan.next(known),
            },
            is_open: week.is_some(),
            ranks: standings.iter().map(|clan| clan.rank(top)).collect(),
            last: clan.awards(known),
        }
    }
}
