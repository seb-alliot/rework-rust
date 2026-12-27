//! What this page answers, as sent in JSON.

use runique::prelude::{Serialize, serde_json::Value};

use crate::ladder::Ladder;
use base_writing::format::iso_date;
use entities_progression::ranked_config::Model;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedSettings {
    pub config: ShownSettings,
    pub ladder: Ladder,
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

pub(super) fn settings_as_json(settings: Model) -> ShownSettings {
    ShownSettings {
        guild_id: settings.guild_id,
        enabled: settings.enabled,
        rp_per_xp: settings.rp_per_xp,
        reaction_rp: settings.reaction_rp,
        reaction_daily_cap: settings.reaction_daily_cap,
        daily_rp_cap: settings.daily_rp_cap,
        streak_enabled: settings.streak_enabled,
        streak_bonus_per_day: settings.streak_bonus_per_day,
        streak_max_bonus: settings.streak_max_bonus,
        streak_grace_days: settings.streak_grace_days,
        streak_weekly_freezes: settings.streak_weekly_freezes,
        streak_max_freezes: settings.streak_max_freezes,
        decay_enabled: settings.decay_enabled,
        decay_grace_days: settings.decay_grace_days,
        decay_rp_per_day: settings.decay_rp_per_day,
        decay_percent_per_day: settings.decay_percent_per_day,
        decay_floor_tier_key: settings.decay_floor_tier_key,
        ladder: settings.ladder,
        ladder_tier_count: settings.ladder_tier_count,
        ladder_base_rp: settings.ladder_base_rp,
        ladder_exponent: settings.ladder_exponent,
        ladder_divisions: settings.ladder_divisions,
        tier_roles_enabled: settings.tier_roles_enabled,
        tier_roles_exclusive: settings.tier_roles_exclusive,
        announce_channel_id: settings.announce_channel_id,
        announce_promotions: settings.announce_promotions,
        announce_demotions: settings.announce_demotions,
        announce_promotion_message: settings.announce_promotion_message,
        announce_demotion_message: settings.announce_demotion_message,
        global_leaderboard: settings.global_leaderboard,
        created_at: iso_date(&settings.created_at),
        updated_at: iso_date(&settings.updated_at),
    }
}
