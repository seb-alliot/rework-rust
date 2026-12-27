//! What this page answers, as sent in JSON.
use runique::prelude::{HashMap, Serialize, serde_json::Value};
use std::borrow::Cow;

use super::{floors::Floor, played::ShownInsights, settings::TowerRules};

/// The settings of the tower and its floors, as the page reads them.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownTowerSettings<'a> {
    #[serde(flatten)]
    pub rules: TowerRules<'a>,
    pub season_started_at: String,
    pub floors: &'a [Floor],
    pub fountain_gold: i32,
}

/// A line of a ranking, with the name and the picture of its climber.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ranked<'a, T> {
    #[serde(flatten)]
    pub climbed: T,
    pub user_id: &'a str,
    pub display_name: &'a str,
    pub avatar_url: Option<Cow<'a, str>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeasonClimbs {
    pub best_floor: i32,
    pub best_rooms: i32,
    pub best_floor_at: Option<String>,
    pub total_runs: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DayClimb<'a> {
    pub floors_cleared: i32,
    pub rooms_explored: i32,
    pub status: &'a str,
    pub ended_at: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TowerAnswer<'a> {
    pub settings: ShownTowerSettings<'a>,
    pub death_map: HashMap<String, HashMap<String, i64>>,
    pub rewards: Vec<Value>,
    pub foes: Vec<ListedFoe<'a>>,
    pub stats: TowerStats,
    pub insights: ShownInsights<'a>,
    pub leaderboard: Vec<Ranked<'a, SeasonClimbs>>,
    pub daily: TowerDaily<'a>,
    pub limits: TowerLimits,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TowerLimits {
    pub rewards_max: u8,
    pub map_size: TowerLimitsMapSize,
    pub map_rooms_max: usize,
    pub floors_max: u16,
}

#[derive(Serialize)]
pub struct TowerLimitsMapSize {
    pub min: i32,
    pub max: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TowerDaily<'a> {
    pub day_key: String,
    pub leaderboard: Vec<Ranked<'a, DayClimb<'a>>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TowerStats {
    pub players: u64,
    pub runs: i64,
    pub active_runs: i64,
    pub best_floor: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedFoe<'a> {
    pub name: &'a str,
    pub emoji: &'a str,
    pub is_boss: bool,
    pub enabled: bool,
}
