//! The settings of the tower, as the bot keeps them. It takes them whole: what a
//! form leaves out would go back to its usual value.
use runique::prelude::serde_json::{self, Value};
use runique::prelude::*;

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub enabled: bool,
    pub name: String,
    pub emoji: String,
    pub description: String,
    /// `COMPRESSED`: a part of the strength of the player is kept; `RESET`: none.
    pub entry_mode: String,
    pub inherit_cap_percent: i64,
    pub title_cap_percent: i64,
    pub floor_growth_percent: i64,
    pub boss_every: i64,
    pub blessing_every: i64,
    pub max_blessings: i64,
    pub shards_per_floor: i64,
    pub shards_per_room: i64,
    pub death_shard_percent: i64,
    pub leave_shard_percent: i64,
    pub skill_price: i64,
    pub weekly_shard_cap: i64,
    pub idle_timeout_minutes: i64,
    pub currency_name: String,
    pub currency_emoji: String,
    pub upgrades: Vec<Upgrade>,
    pub merchant: Merchant,
    /// What follows the last drawn floor: `GENERATE` or `LOOP`.
    pub floors_after: String,
    pub generated_fog: bool,
    pub daily_enabled: bool,
    pub announce_channel_id: Option<String>,
    /// The season and the floors are written on their own.
    #[serde(skip_serializing)]
    pub season_started_at: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing)]
    pub floors: Vec<Value>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Upgrade {
    pub id: String,
    pub enabled: bool,
    /// Empty: that of its effect.
    pub name: String,
    pub emoji: String,
    pub description: String,
    pub effect: String,
    pub per_level: i64,
    pub max_level: i64,
    pub base_cost: i64,
    pub cost_growth_percent: i64,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Merchant {
    /// `POTION`, `HEAL` or `GEAR`.
    pub offers: Vec<String>,
    pub potion_price: i64,
    pub potion_price_per_floor: i64,
    pub heal_price: i64,
    pub heal_price_per_floor: i64,
    pub heal_percent: i64,
    pub gear_price: i64,
    pub gear_price_per_floor: i64,
    pub potion_heal_percent: i64,
}

/// A setting changed at once, as `rpg_tower_switch` of
/// `components/rpg/tower/shared.html` takes it.
#[derive(Serialize)]
pub struct Change {
    pub writes: String,
    pub body: String,
    pub is_on: bool,
}

impl Settings {
    /// Where they are written.
    pub fn writes(api: &str) -> String {
        format!("POST {api}/tower")
    }

    /// The body that writes them all, once `change` is made.
    pub fn with(&self, change: impl FnOnce(&mut Self)) -> String {
        let mut changed = self.clone();
        change(&mut changed);
        serde_json::to_string(&changed).unwrap_or_default()
    }

    /// `is_on`: what the switch shows before `change` is made.
    pub fn change(&self, api: &str, is_on: bool, change: impl FnOnce(&mut Self)) -> Change {
        Change {
            writes: Self::writes(api),
            body: self.with(change),
            is_on,
        }
    }

    pub fn is_compressed(&self) -> bool {
        self.entry_mode != "RESET"
    }
}
