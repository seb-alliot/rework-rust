//! The raid under way, and what the last one gave.
use runique::prelude::*;

use super::{Clock, quests_and_players::PlayerRow};
use crate::server::{
    clans::{
        amount,
        answer::{ClanRaid, Raid, RaidRecap, RaidStatus},
        percent,
    },
    moment,
};
use pages_core::dashboard::shared::{
    discord::discord_text::{Piece, pieces},
    writing::{
        local_dates::{DatedText, LocalDate},
        translated_texts::{text, text_with},
    },
};

#[derive(Serialize)]
pub struct RaidShown {
    pub(super) name: String,
    about: String,
    is_open: bool,
    clock: Option<Clock>,
}

impl RaidShown {
    pub fn of(raid: Option<&Raid>) -> Self {
        let Some(raid) = raid.filter(|raid| raid.status != RaidStatus::Over) else {
            return Self {
                name: text("rpg_public_raid_none_title"),
                about: text("rpg_public_raid_none"),
                is_open: false,
                clock: None,
            };
        };
        let is_open = raid.status == RaidStatus::Open;
        let about = if raid.opposes_clans() {
            "rpg_public_raid_open"
        } else if is_open {
            "rpg_public_raid_guild_mode"
        } else {
            "rpg_public_raid_scheduled"
        };
        Self {
            name: raid.boss_name.clone(),
            about: text_with(about, &[("level", &raid.boss_level.to_string())]),
            is_open,
            clock: Some(if is_open {
                Clock::of(&raid.closes_at, "rpg_public_raid_closes")
            } else {
                Clock::of(&raid.opens_at, "rpg_public_raid_opens")
            }),
        }
    }
}

/// The health left to the boss of a clan: a bar that empties is a boss that
/// falls.
#[derive(Serialize)]
pub struct RaidBar {
    said: String,
    percent: f64,
    is_done: bool,
}

impl RaidBar {
    pub fn of(raid: Option<&ClanRaid>) -> Self {
        match raid {
            None => Self {
                said: text("rpg_public_raid_not_engaged"),
                percent: 0.0,
                is_done: false,
            },
            Some(raid) if raid.defeated => Self {
                said: text("rpg_public_raid_defeated"),
                percent: 100.0,
                is_done: true,
            },
            Some(raid) => Self {
                said: format!("{} / {}", amount(raid.remaining), amount(raid.total)),
                percent: percent(raid.remaining, raid.total),
                is_done: false,
            },
        }
    }
}

/// The last raid, once over.
#[derive(Serialize)]
pub struct RecapShown {
    emoji: Vec<Piece>,
    boss: String,
    ended: DatedText,
    teams: Vec<TeamRow>,
    strikers: Vec<PlayerRow>,
}

#[derive(Serialize)]
struct TeamRow {
    name: String,
    is_winner: bool,
    said: String,
}

impl RecapShown {
    pub fn of(recap: &RaidRecap) -> Self {
        let level = recap.boss_level.to_string();
        let ended = match &recap.resolved_at {
            Some(date) => moment(date),
            None => LocalDate::said("-".to_string()),
        };
        let teams = recap.teams.iter().map(|team| TeamRow {
            name: team.team_name.clone(),
            is_winner: team.defeated,
            said: if team.defeated {
                text("clan_board_raid_downed")
            } else {
                text_with(
                    "clan_board_raid_survived",
                    &[("remaining", &amount(team.remaining_health))],
                )
            },
        });
        let strikers = (1..)
            .zip(&recap.strikers)
            .map(|(place, striker)| PlayerRow {
                rank: format!("{place}"),
                face: striker.person.face(),
                line: text_with(
                    "clan_board_raid_damage",
                    &[
                        ("damage", &amount(striker.damage)),
                        ("assaults", &striker.assaults.to_string()),
                    ],
                ),
            });
        Self {
            emoji: pieces(recap.boss_emoji.as_deref().unwrap_or_default()),
            boss: recap.boss_name.clone(),
            ended: DatedText::said(
                &text_with("clan_board_raid_ended", &[("level", &level)]),
                ended,
            ),
            teams: teams.collect(),
            strikers: strikers.collect(),
        }
    }
}
