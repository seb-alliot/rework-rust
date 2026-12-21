//! The economy of the server, as the bot answers it.
use runique::prelude::*;

/// `/economy/config`.
#[derive(Deserialize)]
pub struct Saved {
    pub config: Config,
}

/// The settings this page shows: the raid's are on the page of the game.
#[derive(Deserialize, Serialize)]
#[serde(rename_all(deserialize = "camelCase"))]
pub struct Config {
    /// Off, members neither earn nor spend, whatever the module says.
    pub enabled: bool,
    pub rpg_enabled: bool,
    pub guilds_enabled: bool,
    pub shop_enabled: bool,
    pub currency_name: String,
    pub currency_emoji: String,
    /// The image itself, `data:image/…`.
    pub currency_icon: Option<String>,
    pub daily_reward_min: i64,
    pub daily_reward_max: i64,
    pub daily_cooldown_hour: i64,
    pub work_reward_min: i64,
    pub work_reward_max: i64,
    pub work_level_bonus: i64,
    pub work_cooldown_min: i64,
    pub work_xp_reward: i64,
    pub adventure_cooldown_min: i64,
    pub fight_cooldown_sec: i64,
    pub boss_cooldown_min: i64,
    pub hunt_energy_percent: i64,
    pub hunt_cooldown_percent: i64,
    pub first_kill_announce: String,
    pub first_kill_channel_id: Option<String>,
    pub max_energy: i64,
    pub energy_recovery_per_hour: i64,
    pub max_bet_amount: i64,
    pub max_daily_bets: i64,
    pub max_transfer_amount: i64,
    pub transfer_cooldown_min: i64,
    pub marketplace_tax_percent: i64,
    pub black_market_enabled: bool,
    pub black_market_interval_days: i64,
    pub black_market_duration_min: i64,
    pub black_market_offer_count: i64,
    pub black_market_max_quantity: i64,
    pub black_market_discount_min: i64,
    pub black_market_discount_max: i64,
    pub black_market_announce: String,
    pub black_market_channel_id: Option<String>,
    pub black_market_role_id: Option<String>,
    /// The next three belong to other modules.
    #[serde(default)]
    pub clans_enabled: bool,
    #[serde(default)]
    pub clan_points_from_rpg: bool,
    #[serde(default)]
    pub leveling_enabled: bool,
    pub shop_difficulty: String,
    pub raid_enabled: bool,
    pub raid_bought_assaults_max: i64,
}
