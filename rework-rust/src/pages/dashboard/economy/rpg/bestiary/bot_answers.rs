//! What the bot answers about the bestiary.
use runique::prelude::*;

const SHIPPED: &str = "GLOBAL";

/// `/economy/monsters`, as the bot answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Answer {
    pub(super) monsters: Vec<Monster>,
    pub(super) battle_stats_days: i64,
    pub(super) samples: ByKind<Fights>,
    pub(super) recommendations: ByKind<Option<String>>,
}

#[derive(Deserialize)]
pub(super) struct ByKind<T> {
    pub(super) boss: T,
    pub(super) monster: T,
}

#[derive(Deserialize)]
pub(super) struct Fights {
    pub(super) battles: i64,
    wins: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Monster {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) description: String,
    pub(super) emoji: String,
    pub(super) level: i64,
    pub(super) health: i64,
    pub(super) attack: i64,
    pub(super) defense: i64,
    pub(super) speed: i64,
    pub(super) xp_reward: i64,
    pub(super) coin_reward: i64,
    pub(super) is_boss: bool,
    pub(super) boss_respawn_hours: Option<i64>,
    pub(super) clan_points: i64,
    pub(super) first_kill_coin_reward: i64,
    pub(super) first_kill_xp_reward: i64,
    pub(super) first_kill_item_name: Option<String>,
    pub(super) first_kill_clan_points: i64,
    pub(super) first_kill_role_id: Option<String>,
    pub(super) first_kill_title_id: Option<String>,
    pub(super) win_title_id: Option<String>,
    pub(super) enabled: bool,
    scope: String,
    pub(super) overrides_global: bool,
    #[serde(default)]
    pub(super) drops: Vec<Loot>,
    pub(super) battles: Fights,
    /// Whether its figures aren't those of the level anymore.
    pub(super) off_difficulty: Option<bool>,
    pub(super) first_kill: Option<FirstKill>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Loot {
    pub(super) item_name: String,
    pub(super) emoji: String,
    /// Out of 1.
    chance: f64,
    #[serde(default)]
    pub(super) coin_bonus: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct FirstKill {
    user_id: String,
    display_name: Option<String>,
    pub(super) at: DateTime<Utc>,
}

impl Fights {
    /// In percent.
    pub(super) fn win_rate(&self) -> Option<i64> {
        (self.battles > 0).then(|| (self.wins as f64 / self.battles as f64 * 100.0).round() as i64)
    }
}

impl Loot {
    /// In percent.
    pub(super) fn chance(&self) -> i64 {
        (self.chance * 100.0).round() as i64
    }
}

impl Monster {
    pub(super) fn is_shipped(&self) -> bool {
        self.scope == SHIPPED
    }

    pub(super) fn has_first_kill_reward(&self) -> bool {
        self.first_kill_coin_reward > 0
            || self.first_kill_xp_reward > 0
            || self.first_kill_clan_points > 0
            || is_filled(&self.first_kill_item_name)
            || is_filled(&self.first_kill_role_id)
            || is_filled(&self.first_kill_title_id)
    }
}

fn is_filled(value: &Option<String>) -> bool {
    value.as_ref().is_some_and(|value| !value.is_empty())
}

impl FirstKill {
    pub(super) fn name(&self) -> &str {
        self.display_name.as_deref().unwrap_or(&self.user_id)
    }
}
