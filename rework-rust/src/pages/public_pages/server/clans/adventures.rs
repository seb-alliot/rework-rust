//! The raid, the quests and the players of the RPG, as
//! `components/public_server/adventures.html` shows them.
use runique::prelude::*;

use super::{
    Asked, amount,
    answer::{ClanRaid, Player, Progress, Quest, Raid, RaidRecap, RaidStatus, Rpg, RpgClan},
    matches, percent,
};
use crate::pages::{
    dashboard::{
        economy::quests::objectives,
        shared::{
            discord_text::{Piece, pieces},
            local_dates::{DatedText, LocalDate},
            translated_texts::{text, text_with},
        },
    },
    public_pages::server::{Face, moment},
};

/// What the lists shared by `/rpg` and `/clan-rpg` say.
pub const TEXTS: &[&str] = &[
    "rpg_public_no_clan",
    "rpg_public_quest_done",
    "rpg_public_refresh",
    "rpg_public_solo_quests",
    "rpg_public_solo_title",
];

/// The time left in a sentence, kept by `js/shared/server_page.js`.
#[derive(Clone, Serialize)]
pub struct Clock {
    until: String,
    /// With its `{time}`.
    sentence: String,
    over: String,
}

impl Clock {
    fn of(date: &DateTime<Utc>, name: &str) -> Self {
        let now = text("rpg_public_now");
        Self {
            until: date.to_rfc3339(),
            sentence: text(name),
            over: text_with(name, &[("time", &now)]),
        }
    }
}

#[derive(Serialize)]
pub struct RaidShown {
    name: String,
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

/// How the clans do together.
#[derive(Serialize)]
pub struct Summary {
    engaged: String,
    /// Only while the clans fight a raid each on their side.
    bosses_down: Option<String>,
}

impl RpgClan {
    /// They touched the raid, or a quest.
    fn is_engaged(&self) -> bool {
        let touched = |raid: &ClanRaid| raid.defeated || raid.remaining < raid.total;
        self.raid.as_ref().is_some_and(touched)
            || self.quests.iter().any(|quest| quest.current > 0.0)
    }
}

impl Rpg {
    pub fn raid_of_clans(&self) -> Option<&Raid> {
        self.raid.as_ref().filter(|raid| raid.opposes_clans())
    }

    pub fn summary(&self) -> Summary {
        let engaged = self.clans.iter().filter(|clan| clan.is_engaged()).count();
        let is_down = |clan: &&RpgClan| clan.raid.as_ref().is_some_and(|raid| raid.defeated);
        let down = self.clans.iter().filter(is_down).count();
        Summary {
            engaged: text_with(
                "rpg_public_summary",
                &[
                    ("engaged", &engaged.to_string()),
                    ("total", &self.clans.len().to_string()),
                ],
            ),
            bosses_down: (down > 0 && self.raid_of_clans().is_some())
                .then(|| text_with("rpg_public_summary_bosses", &[("count", &down.to_string())])),
        }
    }
}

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
    quests: Vec<QuestShown>,
}

#[derive(Serialize)]
struct PlayerRow {
    rank: String,
    face: Face,
    line: String,
}

impl PlayerRow {
    fn of(player: &Player) -> Self {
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
