//! What the bot answers about the prestige ranking.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

/// `/ranked`, as the bot answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub config: Config,
    /// The one the bot applies: the server's own, or the usual one.
    #[serde(default)]
    pub ladder: Vec<Tier>,
    #[serde(default)]
    pub tier_roles: Vec<TierRole>,
    #[serde(default)]
    pub tier_role_sync: RoleSync,
    #[serde(default)]
    pub stats: Stats,
    #[serde(default)]
    pub streaks: Vec<Streak>,
    #[serde(default)]
    pub events: Vec<Event>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    pub rp_per_xp: f64,
    pub reaction_rp: i64,
    pub reaction_daily_cap: i64,
    pub daily_rp_cap: i64,
    pub streak_enabled: bool,
    pub streak_bonus_per_day: f64,
    pub streak_max_bonus: f64,
    pub streak_grace_days: i64,
    pub streak_weekly_freezes: i64,
    pub streak_max_freezes: i64,
    pub decay_enabled: bool,
    pub decay_grace_days: i64,
    pub decay_rp_per_day: i64,
    pub decay_percent_per_day: f64,
    pub decay_floor_tier_key: Option<String>,
    pub ladder_tier_count: i64,
    pub ladder_base_rp: i64,
    pub ladder_exponent: f64,
    pub ladder_divisions: i64,
    pub tier_roles_enabled: bool,
    pub tier_roles_exclusive: bool,
    pub announce_channel_id: Option<String>,
    pub announce_promotions: bool,
    pub announce_demotions: bool,
    pub announce_promotion_message: Option<String>,
    pub announce_demotion_message: Option<String>,
    pub global_leaderboard: bool,
}

impl Config {
    /// What the forms may send, as it is saved: `saved_settings.js` leaves out
    /// of a write what didn't change. Sending the curve again would draw the
    /// ladder again, over one set tier by tier.
    pub fn saved(&self) -> Value {
        json!({
            "rpPerXp": self.rp_per_xp,
            "reactionRp": self.reaction_rp,
            "reactionDailyCap": self.reaction_daily_cap,
            "dailyRpCap": self.daily_rp_cap,
            "streakEnabled": self.streak_enabled,
            "streakBonusPerDay": self.streak_bonus_per_day,
            "streakMaxBonus": self.streak_max_bonus,
            "streakGraceDays": self.streak_grace_days,
            "streakWeeklyFreezes": self.streak_weekly_freezes,
            "streakMaxFreezes": self.streak_max_freezes,
            "decayEnabled": self.decay_enabled,
            "decayGraceDays": self.decay_grace_days,
            "decayRpPerDay": self.decay_rp_per_day,
            "decayPercentPerDay": self.decay_percent_per_day,
            "decayFloorTierKey": self.decay_floor_tier_key,
            "ladderTierCount": self.ladder_tier_count,
            "ladderBaseRp": self.ladder_base_rp,
            "ladderExponent": self.ladder_exponent,
            "ladderDivisions": self.ladder_divisions,
            "announcePromotionMessage": self.announce_promotion_message,
            "announceDemotionMessage": self.announce_demotion_message,
        })
    }
}

/// A step of the ladder.
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tier {
    pub key: String,
    pub name: String,
    pub min_rp: i64,
    /// `#rrggbb`.
    pub color: String,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TierRole {
    pub tier_key: String,
    pub role_id: String,
}

/// How far the bot is in giving each member the role of their tier.
#[derive(Clone, Copy, Default, Deserialize, Serialize)]
pub struct RoleSync {
    pub pending: i64,
    pub done: i64,
    pub updated: i64,
    pub failed: i64,
    pub running: bool,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Stats {
    pub ranked_members: i64,
    pub total_rp: i64,
    pub active_streaks: i64,
    pub best_streak: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Streak {
    pub rank: i64,
    pub user_id: String,
    pub streak_days: i64,
    #[serde(default)]
    pub flames: usize,
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    pub id: String,
    pub name: String,
    pub multiplier: f64,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub status: String,
    #[serde(default)]
    pub participants: i64,
    #[serde(default)]
    pub bonus_rp_granted: i64,
}
