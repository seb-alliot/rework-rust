//! What the bot answers about the clans.
use runique::prelude::*;

/// `/clans`, as the bot answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    /// Off after a full reset, while the module itself stays on.
    pub clans_enabled: bool,
    pub clan_auto_assign_on_join: bool,
    #[serde(default)]
    pub clan_weekly_digest: bool,
    pub current_clan_season: i64,
    pub clan_xp_from_level_up: bool,
    pub clan_xp_per_level_up: i64,
    #[serde(default)]
    pub clan_xp_level_up_proportional: bool,
    #[serde(default = "usual_reference_level")]
    pub clan_xp_reference_level: i64,
    pub clan_xp_from_boost: bool,
    pub clan_xp_per_boost: i64,
    pub clan_announcement_channel_id: Option<String>,
    #[serde(default)]
    pub clan_points_feed_channel_id: Option<String>,
    pub clan_reward_giveaway: bool,
    pub clan_reward_leader_role: bool,
    /// Instants, as the bot writes them.
    pub clan_season_starts_at: Option<String>,
    pub clan_season_ends_at: Option<String>,
    #[serde(flatten)]
    pub bets: BetSettings,
    pub clans: Vec<Clan>,
    pub task_in_progress: Option<Task>,
}

fn usual_reference_level() -> i64 {
    25
}

/// The settings of the bets, which the bot always answers within their bounds.
/// The template reads them under the names the bot gives them.
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BetSettings {
    pub bets_enabled: bool,
    pub bet_channel_id: Option<String>,
    pub bet_announcement_channel_id: Option<String>,
    pub bet_min_stake: i64,
    pub bet_max_stake: i64,
    pub bet_max_open_per_member: i64,
    pub bet_accept_window_hours: i64,
    pub bet_allow_debt: bool,
    pub bet_max_debt: i64,
    pub bet_debt_reset_on_season: bool,
    #[serde(default)]
    pub bet_resolver_role_ids: Vec<String>,
    pub bet_allow_pool: bool,
    pub bet_allow_teams: bool,
    pub bet_allow_open: bool,
    pub bet_stake_mode: String,
    pub bet_max_participants: i64,
    pub bet_max_sides: i64,
    pub bet_season_reward_enabled: bool,
    pub bet_season_reward_role_id: Option<String>,
    pub bet_reward_top1: i64,
    pub bet_reward_top2: i64,
    pub bet_reward_top3: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Clan {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub role_id: String,
    /// Its headquarters.
    pub general_channel_id: Option<String>,
    pub leader_role_id: Option<String>,
    #[serde(default)]
    pub member_count: i64,
    /// Of the season under way.
    #[serde(default)]
    pub total_xp: i64,
}

/// What the bot is doing to every member, a few at a time.
#[derive(Deserialize)]
pub struct Task {
    /// `distribute`, `clear`, `dedupe` or `rebalance`.
    #[serde(rename = "type")]
    pub kind: String,
    pub processed: i64,
    pub total: i64,
}

/// `/clans/bets`: the first fifty of each, and how many there are.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Wagers {
    #[serde(default)]
    pub bets: Vec<Bet>,
    #[serde(default)]
    pub debts: Vec<Debt>,
    pub bet_count: Option<i64>,
    pub debt_count: Option<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bet {
    pub subject: String,
    pub stake: i64,
    pub season: i64,
    pub status: String,
    #[serde(default)]
    pub sides: Vec<Side>,
    #[serde(default)]
    pub pot: i64,
    /// What was staked without being owned.
    #[serde(default)]
    pub credit_used: i64,
}

#[derive(Deserialize)]
pub struct Side {
    pub label: String,
    /// None for a side anyone may join.
    pub capacity: Option<i64>,
    #[serde(default)]
    pub won: bool,
    #[serde(default)]
    pub members: Vec<Bettor>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bettor {
    pub user_id: String,
    pub display_name: Option<String>,
    pub clan_name: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Debt {
    pub user_id: String,
    pub display_name: Option<String>,
    pub amount: i64,
    /// Still staked in bets nobody settled.
    #[serde(default)]
    pub engaged: i64,
    /// Owed whatever happens.
    #[serde(default)]
    pub firm: i64,
}

/// `/leveling`: only the curve of the levels is read.
#[derive(Deserialize)]
pub struct Levels {
    pub config: Option<LevelCurve>,
}

/// What a level costs, as the server set it.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LevelCurve {
    #[serde(rename(deserialize = "curveBaseXp"))]
    pub base_xp: Option<f64>,
    #[serde(rename(deserialize = "curveLinearXp"))]
    pub linear_xp: Option<f64>,
    #[serde(rename(deserialize = "curveExponent"))]
    pub exponent: Option<f64>,
    pub max_level: Option<f64>,
}
