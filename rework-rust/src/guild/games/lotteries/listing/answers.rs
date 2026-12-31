//! What this page answers, as sent in JSON.
use runique::prelude::{Serialize, serde_json::Value};

use super::ListedItem;
use crate::{
    WithIdentity,
    stored::{Offer, Prize},
};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListingAnswer<'a> {
    pub lotteries: Vec<ListedLottery<'a>>,
    pub items: Vec<ListedItem>,
    pub economy_enabled: bool,
    pub rpg_enabled: bool,
    pub currency: ListingCurrency,
    pub bot_role_access: Option<Value>,
    pub can_create_events: Option<bool>,
}

/// A lottery, whole, with what the page shows next to it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedLottery<'a> {
    #[serde(flatten)]
    pub row: Value,
    pub message_url: Option<String>,
    pub participants: i64,
    pub interested: Option<i64>,
    pub unrefunded_purchases: i64,
    pub winners: Vec<WithIdentity<'a, ListedWinner<'a>>>,
    pub requests: Vec<WithIdentity<'a, ListedRequest<'a>>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedWinner<'a> {
    pub id: &'a str,
    pub rank: i32,
    pub prize: Option<Prize<'a>>,
    pub paid_at: Option<String>,
    pub failure: Option<&'a str>,
    pub attempts: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedRequest<'a> {
    pub id: &'a str,
    pub tickets: i32,
    pub offer: Option<Offer<'a>>,
    pub created_at: String,
}

#[derive(Serialize)]
pub struct ListingCurrency {
    pub name: String,
    pub emoji: String,
}
