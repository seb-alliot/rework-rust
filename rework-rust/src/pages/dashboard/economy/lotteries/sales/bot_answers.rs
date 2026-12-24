//! What the bot answers about the sales.
use runique::prelude::*;

use crate::answer::Offer;

/// `/lotteries/{id}/stats`, as the bot answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Stats {
    pub(super) tickets: i64,
    pub(super) purchases: i64,
    pub(super) participants: i64,
    /// The hours when something was sold, in order.
    pub(super) timeline: Vec<Slot>,
    pub(super) offers: Vec<SoldOffer>,
    pub(super) top_buyers: Vec<Buyer>,
    pub(super) revenue: Revenue,
}

#[derive(Deserialize)]
pub(super) struct Slot {
    pub(super) hour: DateTime<Utc>,
    pub(super) tickets: i64,
}

#[derive(Deserialize)]
pub(super) struct SoldOffer {
    pub(super) offer: Offer,
    pub(super) tickets: i64,
    pub(super) purchases: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Buyer {
    pub(super) user_id: String,
    pub(super) tickets: i64,
    pub(super) name: Option<String>,
    pub(super) avatar_url: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct Revenue {
    pub(super) coins: i64,
    pub(super) items: Vec<PaidItem>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct PaidItem {
    pub(super) item_id: String,
    pub(super) quantity: i64,
}

/// `/lotteries/{id}/members/{member}`, as the bot answers it.
#[derive(Deserialize)]
pub(super) struct Sheet {
    pub(super) tickets: i64,
    pub(super) purchases: Vec<Purchase>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Purchase {
    pub(super) tickets: i64,
    pub(super) offer: Option<Offer>,
    pub(super) status: String,
    pub(super) created_at: DateTime<Utc>,
    #[serde(default)]
    pub(super) refunded: bool,
}
