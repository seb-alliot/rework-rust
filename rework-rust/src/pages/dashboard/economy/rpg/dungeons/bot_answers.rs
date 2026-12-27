//! What the bot answers about the dungeons.
use runique::prelude::*;

use crate::prizes::Prize;

/// `/economy/dungeons`, as the bot answers it.
#[derive(Deserialize)]
pub(super) struct Answer {
    pub(super) dungeons: Vec<Dungeon>,
    pub(super) bosses: Vec<Boss>,
    pub(super) limits: Limits,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Limits {
    pub(super) floors_max: usize,
    pub(super) dungeons_max: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Dungeon {
    pub(super) id: String,
    pub(super) name: String,
    #[serde(default)]
    pub(super) description: String,
    pub(super) emoji: String,
    pub(super) level_required: i64,
    pub(super) energy_cost: i64,
    pub(super) cooldown_hours: i64,
    pub(super) boss_names: Vec<String>,
    completion_coins: i64,
    completion_xp: i64,
    completion_item_name: Option<String>,
    completion_title_id: Option<String>,
    completion_role_id: Option<String>,
    first_clear_coins: i64,
    first_clear_xp: i64,
    first_clear_item_name: Option<String>,
    first_clear_title_id: Option<String>,
    first_clear_role_id: Option<String>,
    pub(super) enabled: bool,
    pub(super) floors: Vec<Floor>,
    pub(super) runs: i64,
    pub(super) completions: i64,
    pub(super) defeats: i64,
    pub(super) completion_title: Option<Named>,
    pub(super) first_clear_title: Option<Named>,
    /// Who went through it before anyone else.
    pub(super) first_clear: Option<Winner>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Floor {
    pub(super) boss_name: String,
    /// `false` once its boss is gone from the bestiary: no one enters anymore.
    pub(super) found: bool,
    pub(super) emoji: Option<String>,
    pub(super) level: Option<i64>,
    pub(super) boss_enabled: Option<bool>,
}

#[derive(Deserialize)]
pub(super) struct Named {
    pub(super) name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Winner {
    pub(super) user_id: String,
    pub(super) display_name: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Boss {
    pub(super) name: String,
    pub(super) emoji: String,
    pub(super) level: i64,
    pub(super) health: i64,
    pub(super) xp_reward: i64,
    pub(super) coin_reward: i64,
    /// Off in the bestiary, it is only met in the dungeons.
    pub(super) enabled: bool,
}

impl Dungeon {
    pub(super) fn chest(&self) -> Prize<'_> {
        Prize {
            coins: self.completion_coins,
            xp: self.completion_xp,
            item: self.completion_item_name.as_deref(),
            title: self.completion_title_id.as_deref(),
            role: self.completion_role_id.as_deref(),
        }
    }

    pub(super) fn first_clear(&self) -> Prize<'_> {
        Prize {
            coins: self.first_clear_coins,
            xp: self.first_clear_xp,
            item: self.first_clear_item_name.as_deref(),
            title: self.first_clear_title_id.as_deref(),
            role: self.first_clear_role_id.as_deref(),
        }
    }
}
