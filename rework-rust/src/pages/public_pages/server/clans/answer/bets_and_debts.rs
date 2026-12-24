//! The bets between clans, and what the clans owe.
use runique::prelude::*;

use super::Person;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Debts {
    pub total: f64,
    pub total_engaged: f64,
    pub debtor_count: i64,
    pub clans: Vec<ClanDebts>,
    #[serde(default)]
    pub unaffiliated: Vec<Debtor>,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClanDebts {
    pub id: String,
    pub name: String,
    pub role_color: Option<String>,
    pub total_debt: f64,
    pub total_engaged: f64,
    pub debtor_count: i64,
    pub debtors: Vec<Debtor>,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Debtor {
    #[serde(flatten)]
    pub person: Person,
    pub amount: f64,
    /// The part staked in bets that aren't settled: it goes if the bet falls.
    pub engaged: f64,
    pub clan_id: Option<String>,
    pub clan_name: Option<String>,
    pub clan_color: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bet {
    pub subject: String,
    #[serde(default)]
    pub credit_used: f64,
    pub winning_side_label: Option<String>,
    #[serde(default)]
    pub winners: Vec<Side>,
    #[serde(default)]
    pub losers: Vec<Side>,
    pub resolved_at: DateTime<Utc>,
}

/// Someone who took part in a bet.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Side {
    pub display_name: String,
    pub clan_name: Option<String>,
    /// What was won above the stake, never the whole pot.
    pub net_gain: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bettor {
    #[serde(flatten)]
    pub person: Person,
    pub wins: i64,
    pub losses: i64,
    pub net_gain: f64,
    pub best_streak: i64,
    pub podium_rank: Option<i64>,
    #[serde(default)]
    pub reward: f64,
}

/// What the podium earns at the end of the season.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BettorRewards {
    pub top1: f64,
    pub top2: f64,
    pub top3: f64,
    pub role_name: Option<String>,
    pub role_color: Option<String>,
}
