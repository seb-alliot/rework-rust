//! What this page answers, as sent in JSON.
use runique::prelude::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BetsAnswer<'a> {
    pub bet_count: u64,
    pub debt_count: u64,
    pub bets: Vec<ShownBet<'a>>,
    pub debts: Vec<ListedDebt<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedDebt<'a> {
    pub user_id: &'a str,
    pub display_name: Option<&'a str>,
    pub amount: i32,
    pub engaged: i64,
    pub firm: i64,
    pub source: &'a str,
    pub created_at: String,
}

#[derive(Serialize)]
pub struct ShownSide<'a> {
    pub id: &'a str,
    pub label: &'a str,
    pub capacity: Option<i32>,
    pub won: bool,
    pub members: Vec<ShownMember<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownBet<'a> {
    pub id: &'a str,
    pub subject: &'a str,
    pub stake: i32,
    pub stake_mode: &'a str,
    pub shape: &'a str,
    pub access: &'a str,
    pub season: i32,
    pub status: &'a str,
    pub sides: Vec<ShownSide<'a>>,
    pub pot: i64,
    pub credit_used: i64,
    pub winning_side_id: Option<&'a str>,
    pub resolved_by_id: Option<&'a str>,
    pub resolved_at: Option<String>,
    pub created_at: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownMember<'a> {
    pub user_id: &'a str,
    pub display_name: Option<&'a str>,
    pub clan_name: Option<&'a String>,
    pub status: &'a str,
    pub engaged: i32,
    pub debt: i32,
    pub payout: i32,
}
