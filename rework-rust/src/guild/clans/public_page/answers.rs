//! What the public page of the clans is given, under the names it reads.
use runique::prelude::*;

use crate::bets::standings::Standing;
use guild_core::public_page::ShownServer;

/// What a server without clans answers.
#[derive(Serialize)]
pub struct Closed {
    pub enabled: bool,
    #[serde(flatten)]
    pub server: ShownServer,
    pub clans: [(); 0],
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Board {
    pub enabled: bool,
    pub bets_enabled: bool,
    pub recent_bets: Vec<ShownBet>,
    pub bettors: Vec<Bettor>,
    pub bettor_rewards: Option<BettorRewards>,
    pub debts_enabled: bool,
    pub debts: Option<Debts>,
    pub current_clan_season: i32,
    pub clan_season_starts_at: Option<String>,
    pub clan_season_ends_at: Option<String>,
    #[serde(flatten)]
    pub server: ShownServer,
    pub clans: Vec<ShownClan>,
    pub recent_scores: Vec<Score>,
}

/// What a search finds.
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    pub participants: Vec<Participant>,
    pub scores: Vec<Score>,
    /// How many of those found scored in each clan.
    pub match_counts: HashMap<String, i64>,
    pub bets: Vec<ShownBet>,
    pub bettors: Vec<Bettor>,
    pub debts: Vec<Debtor>,
}

/// The name and the picture someone goes by.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Face {
    pub display_name: String,
    pub avatar_url: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownClan {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub role_id: String,
    pub role_color: Option<String>,
    pub total_xp: i64,
    pub member_count: i64,
    pub top_participants: Vec<Ranked>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ranked {
    pub user_id: String,
    pub rank: usize,
    pub xp: i32,
    #[serde(flatten)]
    pub face: Face,
}

/// Someone found by the search. Without a point they have no rank.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Participant {
    pub user_id: String,
    pub clan_id: String,
    pub clan_name: Option<String>,
    pub clan_color: Option<String>,
    pub rank: Option<u64>,
    pub xp: i32,
    #[serde(flatten)]
    pub face: Face,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Score {
    pub id: String,
    pub amount: i32,
    /// The part of a stake the member didn't have: it moved no score, but
    /// explains the repayment that shows later.
    pub credit: i32,
    pub source: String,
    /// Given to the clan as a whole.
    pub is_clan: bool,
    pub user_id: Option<String>,
    #[serde(flatten)]
    pub face: Face,
    pub clan_name: Option<String>,
    pub clan_color: Option<String>,
    pub created_at: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownBet {
    pub id: String,
    pub subject: String,
    pub stake: i32,
    pub shape: String,
    pub access: String,
    pub pot: i64,
    pub credit_used: i64,
    pub winning_side_label: Option<String>,
    pub winners: Vec<BetMember>,
    pub losers: Vec<BetMember>,
    pub resolved_at: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BetMember {
    pub user_id: String,
    #[serde(flatten)]
    pub face: Face,
    pub clan_name: Option<String>,
    /// What was won above the stake, never the whole payout.
    pub net_gain: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bettor {
    #[serde(flatten)]
    pub standing: Standing,
    #[serde(flatten)]
    pub face: Face,
    pub podium_rank: Option<usize>,
    pub reward: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BettorRewards {
    pub top1: i32,
    pub top2: i32,
    pub top3: i32,
    pub role_name: Option<String>,
    pub role_color: Option<String>,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Debts {
    pub total: i64,
    pub total_engaged: i64,
    pub debtor_count: u64,
    /// Who owes and is in no clan: nothing else would show them.
    pub unaffiliated: Vec<Debtor>,
    pub top: Vec<Debtor>,
    pub clans: Vec<ClanDebts>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClanDebts {
    pub id: String,
    pub name: String,
    pub role_color: Option<String>,
    pub total_debt: i64,
    pub total_engaged: i64,
    pub debtor_count: usize,
    pub debtors: Vec<Debtor>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Debtor {
    pub user_id: String,
    #[serde(flatten)]
    pub face: Face,
    pub amount: i32,
    /// The part still at stake in open bets: it goes if they fall.
    pub engaged: i64,
    pub firm: i64,
    pub clan_id: Option<String>,
    pub clan_name: Option<String>,
    pub clan_color: Option<String>,
    pub since: String,
}
