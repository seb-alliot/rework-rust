//! A climb, as it is kept in the database between two actions. Its shape is
//! the one the bot reads and writes (`TowerState`): a climb started by one can
//! be gone on with by the other.
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{encounter::Encounter, notices::Notice};
use crate::{
    chance::js_numbers::as_js,
    tower::{
        choices::{EventId, Heat, Mechanic, RoomKind, Trait},
        map::{Direction, Floor},
        numbers::{
            blessings::Blessings,
            gear::{Gear, GearSet},
            merchant::Offer,
            skills::TowerSkill,
            stats::CoreStats,
        },
        rules::ClimbRules,
    },
};

/// What the player is asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Phase {
    Doors,
    Combat,
    Loot,
    Blessing,
    Merchant,
    Event,
    Mercenary,
    Mentor,
    Entry,
    Toll,
    Fountain,
    Oracle,
}

/// What stands behind a door, for the climbs without any map.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Door {
    Combat,
    Elite,
    Treasure,
    Campfire,
    Merchant,
    Event,
    Boss,
}

/// What is known of a door or a room before going in.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct RoomInfo {
    pub traits: Vec<Trait>,
    pub mechanic: Option<Mechanic>,
    pub event: Option<EventId>,
}

/// The gear left by someone who fell in this room, in another climb.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ghost {
    pub room_id: String,
    pub user_id: String,
    pub run_id: String,
    pub gear: Gear,
}

/// A wandering monster still alive: its lair, whose settings it keeps, and
/// where it is.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Wanderer {
    #[serde(rename = "spawn")]
    pub lair: String,
    pub pos: String,
    pub radius: i32,
}

/// A room beside the player's.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Move {
    pub room_id: String,
    #[serde(rename = "type")]
    pub kind: RoomKind,
    pub direction: Direction,
    #[serde(rename = "cleared")]
    pub is_cleared: bool,
}

/// Where the player is. The floor is copied when they reach it: drawing it
/// again only touches those they haven't reached.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Place {
    pub layout: Floor,
    /// The rooms cleared since the start, plus one: the strength of the
    /// monsters follows it. Missing from the oldest climbs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depth: Option<i32>,
    /// The difficulty when the floor was reached, and the depth it was at.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub floor_base: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub floor_start: Option<i32>,
    /// The room of the player.
    pub pos: String,
    /// The rooms done, crossed again for free.
    pub cleared: Vec<String>,
    /// The room they came from, where fleeing brings them back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prev: Option<String>,
    #[serde(default)]
    pub rooms: BTreeMap<String, RoomInfo>,
    #[serde(default)]
    pub ghosts: Vec<Ghost>,
    #[serde(default)]
    pub steps: i32,
    /// The entrances to choose from, gone once one is chosen.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub entry_choices: Vec<String>,
    #[serde(default)]
    pub wanderers: Vec<Wanderer>,
    /// An oracle lifted the fog.
    #[serde(rename = "revealed", default)]
    pub is_revealed: bool,
    /// The way to the exit an oracle showed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub oracle_path: Option<Vec<String>>,
    /// The rooms the clan of the player already conquered.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conquered: Vec<String>,
    /// The rooms on fire. `None` for a floor reached before fires spread:
    /// there, every new room burns.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fire: Option<Vec<String>>,
    #[serde(default)]
    pub mist_lifted: bool,
}

/// The event of the room.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct CurrentEvent {
    pub id: EventId,
}

/// The waves of a trial. Nobody flees from one.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrialProgress {
    pub wave: i32,
    pub waves: i32,
    #[serde(default = "plain_power", serialize_with = "as_js")]
    pub power: f64,
    #[serde(default)]
    pub power_reward: bool,
    /// Whether it pays like a guardian.
    #[serde(rename = "reward", default)]
    pub is_rewarded: bool,
}

const fn plain_power() -> f64 {
    1.0
}

/// A change of weather, shown once.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Weather {
    MistLifted,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClimbState {
    /// The version of this shape.
    pub v: i32,
    /// Where the luck of the climb is.
    pub rng: i32,
    pub base: CoreStats,
    #[serde(serialize_with = "as_js")]
    pub hp: f64,
    #[serde(serialize_with = "as_js")]
    pub gold: f64,
    pub potions: i32,
    pub gear: GearSet,
    pub blessings: Blessings,
    pub skills: Vec<TowerSkill>,
    pub phase: Phase,
    pub doors: Vec<Door>,
    pub encounter: Option<Encounter>,
    pub pending_loot: Option<Gear>,
    pub blessing_due: bool,
    pub blessing_choices: Vec<String>,
    pub merchant: Vec<Offer>,
    #[serde(serialize_with = "as_js")]
    pub shards: f64,
    pub floors_cleared: i32,
    pub kills: i32,
    #[serde(default)]
    pub boss_kills: i32,
    /// The share of gold and loot the upgrades add.
    #[serde(default, serialize_with = "as_js")]
    pub fortune: f64,
    /// The print of each floor reached. Climbs older than this don't count.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub floor_keys: Option<Vec<String>>,
    pub notice: Option<Notice>,
    pub map: Option<Place>,
    #[serde(default)]
    pub moves: Vec<Move>,
    /// Missing from the oldest climbs, which follow the settings of the day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rules: Option<ClimbRules>,
    #[serde(default)]
    pub merchant_rerolled: bool,
    /// Right after a guardian, leaving keeps every shard.
    #[serde(default)]
    pub safe_leave: bool,
    /// The number the floors come from.
    #[serde(default)]
    pub seed: i32,
    #[serde(default)]
    pub door_info: Vec<RoomInfo>,
    #[serde(default)]
    pub event: Option<CurrentEvent>,
    /// The cursed pacts signed.
    #[serde(default)]
    pub curse: i32,
    #[serde(default)]
    pub trial: Option<TrialProgress>,
    /// A mercenary fights until the end of the floor.
    #[serde(rename = "ally", default)]
    pub has_ally: bool,
    /// The fountain of the server, given before each action.
    #[serde(default, serialize_with = "as_js")]
    pub fountain_pool: f64,
    /// What this action added to it, or took.
    #[serde(default, serialize_with = "as_js")]
    pub fountain_delta: f64,
    /// The skills a mentor may still teach.
    #[serde(default)]
    pub skill_pool: Vec<TowerSkill>,
    #[serde(default)]
    pub mentor: Vec<String>,
    #[serde(default)]
    pub heat: Vec<Heat>,
    /// The climb whose ghost was just found.
    #[serde(default)]
    pub ghost_taken: Option<String>,
    /// The health a fire just took.
    #[serde(default, serialize_with = "as_js")]
    pub burned: f64,
    #[serde(default)]
    pub weather: Option<Weather>,
}
