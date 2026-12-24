//! What the bot answers about the prestige ranking.
use runique::prelude::serde_json::{Map, Value, json};
use runique::{http::request::Request as Page, prelude::*};

use super::steps::percent;
use form_shared::camel_case;
use guild_prestige::formulaires::{Part, RankingSettings, SHOWN_IN_PERCENT};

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
    /// What the forms may send, as it is saved.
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
            "tierRolesEnabled": self.tier_roles_enabled,
            "tierRolesExclusive": self.tier_roles_exclusive,
            "announceChannelId": self.announce_channel_id,
            "announcePromotions": self.announce_promotions,
            "announceDemotions": self.announce_demotions,
            "announcePromotionMessage": self.announce_promotion_message,
            "announceDemotionMessage": self.announce_demotion_message,
            "globalLeaderboard": self.global_leaderboard,
        })
    }

    /// What `sent` changes. Writing the curve again would draw the ladder again,
    /// over one set tier by tier.
    pub fn changes(&self, sent: Map<String, Value>) -> Map<String, Value> {
        let saved = self.saved();
        sent.into_iter()
            .filter(|(name, sent)| !is_same(name, sent, &saved[name.as_str()]))
            .collect()
    }

    /// The form of `part` as the settings are saved, even when the request sends it.
    pub fn form(&self, request: &Page, part: &Part) -> RankingSettings {
        let mut form = request.form::<RankingSettings>(part.name);
        let saved = self.saved();
        for column in RankingSettings::fields().unwrap_or_default() {
            let name = camel_case(column);
            form.add_value(column, &setting_text(&name, &saved[name.as_str()]));
        }
        form
    }
}

/// A setting as its field holds it.
fn setting_text(name: &str, saved: &Value) -> String {
    match (saved.as_f64(), saved) {
        (Some(share), _) if SHOWN_IN_PERCENT.contains(&name) => percent(share).to_string(),
        (Some(number), _) => number.to_string(),
        (_, Value::Bool(is_on)) => is_on.to_string(),
        (_, other) => other.as_str().unwrap_or_default().to_string(),
    }
}

fn is_same(name: &str, sent: &Value, saved: &Value) -> bool {
    match (sent.as_f64(), saved.as_f64()) {
        // Shown rounded: left as it is, it says nothing of a finer share.
        (Some(sent), Some(saved)) if SHOWN_IN_PERCENT.contains(&name) => {
            percent(sent) == percent(saved)
        }
        (Some(sent), Some(saved)) => sent == saved,
        _ if sent.is_boolean() => sent == saved,
        _ => sent.as_str().unwrap_or_default() == saved.as_str().unwrap_or_default(),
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
