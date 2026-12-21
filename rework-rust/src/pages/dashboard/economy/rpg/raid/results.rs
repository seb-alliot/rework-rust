//! What the raids gave, the one that is open first.
use runique::prelude::*;

use super::{Closed, Ended, Open, Team};
use crate::pages::dashboard::{
    economy::rpg::Known,
    shared::{
        discord_text::{Piece, pieces},
        translated_texts::{day, day_and_time, number, text, text_with},
    },
};

#[derive(Serialize)]
pub struct Live {
    emoji: Vec<Piece>,
    title: String,
    teams: Vec<Standing>,
}

#[derive(Serialize)]
struct Standing {
    name: String,
    has_won: bool,
    health: String,
}

#[derive(Serialize)]
pub struct Recap {
    emoji: Vec<Piece>,
    title: String,
    closed: String,
    teams: Vec<Standing>,
    strikers: Vec<Line>,
}

#[derive(Serialize)]
struct Line {
    name: String,
    damage: String,
}

#[derive(Serialize)]
pub struct Past {
    emoji: Vec<Piece>,
    boss: String,
    outcome: String,
}

impl Live {
    pub(super) fn of(open: &Open, teams: &[Team]) -> Self {
        Self {
            emoji: pieces(&open.boss_emoji),
            title: text_with("eco_raid_live_title", &[("boss", &open.boss_name)]),
            teams: teams.iter().map(Standing::of).collect(),
        }
    }
}

impl Standing {
    fn of(team: &Team) -> Self {
        let has_won = team.remaining_health <= 0;
        Self {
            name: team.team_name.clone(),
            has_won,
            health: if has_won {
                text("eco_raid_live_defeated")
            } else {
                format!(
                    "{} / {}",
                    number(team.remaining_health),
                    number(team.total_health)
                )
            },
        }
    }
}

impl Recap {
    pub(super) fn of(recap: &Ended, known: &Known) -> Self {
        let raid = &recap.raid;
        Self {
            emoji: pieces(&raid.boss_emoji),
            title: text_with("eco_raid_recap_title", &[("boss", &raid.boss_name)]),
            closed: text_with(
                "eco_raid_recap_closed",
                &[("date", &day_and_time(&raid.resolved_at, &known.zone))],
            ),
            teams: recap.teams.iter().map(Standing::of).collect(),
            strikers: recap
                .strikers
                .iter()
                .map(|striker| Line {
                    name: striker.display_name.clone(),
                    damage: text_with(
                        "eco_raid_recap_damage",
                        &[
                            ("damage", &number(striker.damage)),
                            ("assaults", &number(striker.assaults)),
                        ],
                    ),
                })
                .collect(),
        }
    }
}

impl Past {
    pub(super) fn of(raid: &Closed, known: &Known) -> Self {
        let date = raid.resolved_at.as_ref().unwrap_or(&raid.opens_at);
        let downed = raid.teams.iter().filter(|team| team.defeated).count();
        let line = text_with(
            "eco_raid_history_line",
            &[
                ("date", &day(date, &known.zone)),
                ("teams", &raid.teams.len().to_string()),
            ],
        );
        let fate = if downed > 0 {
            text_with("eco_raid_history_downed", &[("count", &downed.to_string())])
        } else {
            text("eco_raid_history_survived")
        };
        Self {
            emoji: pieces(&raid.boss_emoji),
            boss: raid.boss_name.clone(),
            outcome: format!("{line} · {fate}"),
        }
    }
}
