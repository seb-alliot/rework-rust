//! The RPG of the clans: its raid, its quests and its players.
use runique::prelude::*;

use super::Person;

/// `/api/public/guilds/{guild_id}/rpg`.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Rpg {
    pub enabled: bool,
    pub clans_enabled: bool,
    pub guild_name: Option<String>,
    pub guild_icon: Option<String>,
    pub clans: Vec<RpgClan>,
    pub quests: Vec<Quest>,
    pub raid: Option<Raid>,
    pub raid_recap: Option<RaidRecap>,
    pub solo: Option<Solo>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RpgClan {
    pub id: String,
    pub name: String,
    pub role_color: Option<String>,
    pub member_count: i64,
    pub raid: Option<ClanRaid>,
    #[serde(default)]
    pub quests: Vec<Progress>,
}

/// The health left to the boss a clan fights.
#[derive(Deserialize)]
pub struct ClanRaid {
    pub remaining: f64,
    pub total: f64,
    pub defeated: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub quest_id: String,
    pub current: f64,
    pub target: f64,
    pub completed: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Quest {
    pub id: String,
    pub name: String,
    pub description: String,
    pub objective: String,
    pub target: f64,
    pub window_hours: f64,
    pub window_ends_at: DateTime<Utc>,
}

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RaidStatus {
    Open,
    Scheduled,
    #[serde(other)]
    Over,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Raid {
    pub status: RaidStatus,
    pub team_mode: String,
    pub boss_name: String,
    pub boss_level: i64,
    pub opens_at: DateTime<Utc>,
    pub closes_at: DateTime<Utc>,
}

impl Raid {
    /// Each clan has its own boss. Otherwise the raid is fought by RPG guilds, and
    /// says nothing of the clans.
    pub fn opposes_clans(&self) -> bool {
        self.status == RaidStatus::Open && self.team_mode == "CLAN"
    }
}

/// The last raid, told for a day.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RaidRecap {
    pub boss_name: String,
    pub boss_emoji: Option<String>,
    pub boss_level: i64,
    pub resolved_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub teams: Vec<Team>,
    #[serde(default)]
    pub strikers: Vec<Striker>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Team {
    pub team_name: String,
    pub remaining_health: f64,
    pub defeated: bool,
}

#[derive(Deserialize)]
pub struct Striker {
    #[serde(flatten)]
    pub person: Person,
    pub damage: f64,
    pub assaults: i64,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Solo {
    pub leaderboard: Vec<Player>,
    pub quests: Vec<Quest>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Player {
    #[serde(flatten)]
    pub person: Person,
    pub rank: i64,
    pub level: i64,
    pub monsters_killed: i64,
    pub bosses_killed: i64,
    pub tower_floor: Option<i64>,
}
