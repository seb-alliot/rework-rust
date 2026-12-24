//! What this page answers, as sent in JSON.

use runique::prelude::Serialize;
use runique::prelude::serde_json::Value;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedSettings {
    pub config: ShownSettings,
    pub ladder: Vec<Value>,
    pub retiered: u64,
    pub tier_roles: Vec<ListedRole>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedRole {
    pub tier_key: String,
    pub role_id: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownSettings {
    pub guild_id: String,
    pub enabled: bool,
    pub rp_per_xp: f64,
    pub reaction_rp: i32,
    pub reaction_daily_cap: i32,
    pub daily_rp_cap: i32,
    pub streak_enabled: bool,
    pub streak_bonus_per_day: f64,
    pub streak_max_bonus: f64,
    pub streak_grace_days: i32,
    pub streak_weekly_freezes: i32,
    pub streak_max_freezes: i32,
    pub decay_enabled: bool,
    pub decay_grace_days: i32,
    pub decay_rp_per_day: i32,
    pub decay_percent_per_day: f64,
    pub decay_floor_tier_key: Option<String>,
    pub ladder: Option<Value>,
    pub ladder_tier_count: i32,
    pub ladder_base_rp: i32,
    pub ladder_exponent: f64,
    pub ladder_divisions: i32,
    pub tier_roles_enabled: bool,
    pub tier_roles_exclusive: bool,
    pub announce_channel_id: Option<String>,
    pub announce_promotions: bool,
    pub announce_demotions: bool,
    pub announce_promotion_message: Option<String>,
    pub announce_demotion_message: Option<String>,
    pub global_leaderboard: bool,
    pub created_at: String,
    pub updated_at: String,
}
