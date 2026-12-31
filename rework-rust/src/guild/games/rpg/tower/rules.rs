//! The rules a climb is played with, frozen when it starts: a setting changed
//! meanwhile doesn't touch it.
use serde::{Deserialize, Serialize};

use super::{
    choices::{FloorsAfter, Mood},
    map::{Floor, floor_at},
    numbers::merchant::MerchantRules,
};

/// A climb older than a rule lacks it, and plays as before it.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClimbRules {
    pub floor_growth_percent: i32,
    /// Only without any map, 0 for never.
    pub boss_every: i32,
    pub blessing_every: i32,
    pub max_blessings: i32,
    pub shards_per_floor: i32,
    #[serde(default)]
    pub shards_per_room: i32,
    #[serde(default)]
    pub merchant: MerchantRules,
    #[serde(default = "start_again")]
    pub floors_after: FloorsAfter,
    /// Whether the generated floors are hidden by a fog.
    #[serde(default = "with_fog")]
    pub generated_fog: bool,
    /// The mood of the day, in place of the one of each floor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub floor_modifier: Option<Mood>,
}

const fn start_again() -> FloorsAfter {
    FloorsAfter::Loop
}

const fn with_fog() -> bool {
    true
}

impl ClimbRules {
    /// The floor a climb finds at this height.
    pub fn floor_at(&self, drawings: &[Floor], floor: i32, seed: i32) -> Floor {
        let found = floor_at(drawings, floor, self.floors_after, seed, self.generated_fog);
        Floor {
            mood: self.floor_modifier.unwrap_or(found.mood),
            ..found
        }
    }
}
