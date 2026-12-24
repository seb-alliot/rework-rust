//! The quests, and the players who go alone.
use runique::prelude::*;

use super::Clock;
use crate::server::{
    Face,
    clans::{
        Asked, amount,
        answer::{Player, Progress, Quest, Rpg},
        matches, percent,
    },
};
use page_quests::objectives;
use pages_core::dashboard::shared::writing::translated_texts::{text, text_with};

#[derive(Clone, Serialize)]
pub struct QuestShown {
    id: String,
    name: String,
    icon: &'static str,
    description: String,
    goal: String,
    clock: Clock,
}

fn icon_of(objective: &str) -> &'static str {
    match objective {
        "MONSTER_KILLS" => "ghost",
        "BOSS_KILLS" => "crown",
        "RAID_ASSAULTS" => "alert-triangle",
        "RAID_DAMAGE" => "sparkles",
        "ITEMS_LOOTED" => "archive",
        "FISH_CAUGHT" => "fish",
        _ => "list-checks",
    }
}

impl QuestShown {
    pub fn of(quest: &Quest) -> Self {
        Self {
            id: quest.id.clone(),
            name: quest.name.clone(),
            icon: icon_of(&quest.objective),
            description: quest.description.clone(),
            goal: text_with(
                "eco_quest_goal",
                &[
                    ("target", &amount(quest.target)),
                    ("objective", &objectives::name_of(&quest.objective)),
                    ("hours", &amount(quest.window_hours)),
                ],
            ),
            clock: Clock::of(&quest.window_ends_at, "rpg_public_quest_resets"),
        }
    }
}

#[derive(Serialize)]
pub struct QuestBar {
    quest: QuestShown,
    said: String,
    percent: f64,
    is_done: bool,
}

/// How far a clan is in each quest still open.
pub fn quest_bars(progress: &[Progress], quests: &[QuestShown]) -> Vec<QuestBar> {
    progress
        .iter()
        .filter_map(|progress| {
            let quest = quests.iter().find(|quest| quest.id == progress.quest_id)?;
            Some(QuestBar {
                quest: quest.clone(),
                said: format!("{} / {}", amount(progress.current), amount(progress.target)),
                percent: percent(progress.current, progress.target),
                is_done: progress.completed,
            })
        })
        .collect()
}

/// The players on their own, and their quests.
#[derive(Serialize)]
pub struct SoloShown {
    /// In place of the players, when there are none.
    nothing: Option<String>,
    players: Vec<PlayerRow>,
    pub(super) quests: Vec<QuestShown>,
}

#[derive(Serialize)]
pub(super) struct PlayerRow {
    pub(super) rank: String,
    pub(super) face: Face,
    pub(super) line: String,
}

impl PlayerRow {
    pub(super) fn of(player: &Player) -> Self {
        let line = text_with(
            "rpg_public_solo_line",
            &[
                ("level", &player.level.to_string()),
                ("monsters", &player.monsters_killed.to_string()),
                ("bosses", &player.bosses_killed.to_string()),
            ],
        );
        let tower = player
            .tower_floor
            .map(|floor| text_with("rpg_public_solo_tower", &[("floor", &floor.to_string())]));
        Self {
            rank: player.rank.to_string(),
            face: player.person.face(),
            line: match tower {
                Some(tower) => format!("{line} · {tower}"),
                None => line,
            },
        }
    }
}

impl SoloShown {
    /// `asked`: the players looked for, on the page that searches.
    pub fn of(rpg: &Rpg, asked: Option<&Asked>) -> Self {
        let words = asked.and_then(Asked::words);
        let (players, quests) = match &rpg.solo {
            Some(solo) => (solo.leaderboard.as_slice(), solo.quests.as_slice()),
            None => Default::default(),
        };
        let players: Vec<_> = players
            .iter()
            .filter(|player| words.is_none_or(|words| matches(&player.person, words)))
            .map(PlayerRow::of)
            .collect();
        Self {
            nothing: players.is_empty().then(|| {
                text(if words.is_some() {
                    "clan_public_search_no_match"
                } else {
                    "rpg_public_solo_empty"
                })
            }),
            players,
            quests: quests.iter().map(QuestShown::of).collect(),
        }
    }
}
