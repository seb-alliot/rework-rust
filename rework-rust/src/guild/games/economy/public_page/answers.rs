//! What the public page of the game is given, under the names it reads.
use runique::prelude::*;

use super::solo::Solo;
use crate::rewards::quests::window_end;
use base_writing::format::iso_date;
use entities_games::rpg_quest as quest;
use guild_core::public_page::ShownServer;

/// What a server without the game answers.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Closed {
    #[serde(flatten)]
    server: ShownServer,
    enabled: bool,
    clans_enabled: bool,
    clans: [(); 0],
    quests: [(); 0],
    raid: (),
    solo: (),
}

impl Closed {
    pub fn of(server: ShownServer) -> Self {
        Self {
            server,
            enabled: false,
            clans_enabled: false,
            clans: [],
            quests: [],
            raid: (),
            solo: (),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Game<'a> {
    #[serde(flatten)]
    pub server: ShownServer,
    pub enabled: bool,
    pub clans_enabled: bool,
    pub solo: Solo,
    pub raid: Option<ShownRaid>,
    pub raid_recap: Option<Recap>,
    pub quests: Vec<ShownQuest>,
    pub clans: Vec<ShownClan<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownClan<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub role_color: Option<String>,
    pub member_count: i64,
    /// `None` while the clan hasn't struck the boss.
    pub raid: Option<ClanRaid>,
    pub quests: Vec<Progress>,
}

#[derive(Serialize)]
pub struct ClanRaid {
    pub remaining: i32,
    pub total: i32,
    pub defeated: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub quest_id: String,
    pub current: i32,
    pub target: i32,
    pub completed: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownQuest {
    id: String,
    name: String,
    description: String,
    objective: &'static str,
    target: i32,
    window_hours: i32,
    /// The same for everyone: the page counts down to it.
    window_ends_at: String,
}

impl ShownQuest {
    pub fn of(quest: &quest::Model, now: DateTime<Utc>) -> Self {
        Self {
            id: quest.id.clone(),
            name: quest.name.clone(),
            description: quest.description.clone(),
            objective: quest.objective.db_value(),
            target: quest.target,
            window_hours: quest.window_hours,
            window_ends_at: iso_date(&window_end(quest.window_hours, now)),
        }
    }
}

/// The raid under way, else the next one.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownRaid {
    pub status: String,
    /// The guilds of the game may fight it rather than the clans.
    pub team_mode: String,
    pub boss_name: String,
    pub boss_level: i32,
    pub opens_at: String,
    pub closes_at: String,
}

/// How the last raid went.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Recap {
    pub boss_name: String,
    pub boss_emoji: String,
    pub boss_level: i32,
    pub resolved_at: Option<String>,
    pub teams: Vec<RecapTeam>,
    pub strikers: Vec<ShownStriker>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecapTeam {
    pub team_name: String,
    pub total_health: i32,
    pub remaining_health: i32,
    pub defeated: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownStriker {
    pub user_id: String,
    pub damage: i64,
    pub assaults: i64,
    pub display_name: String,
    pub avatar_url: Option<String>,
}
