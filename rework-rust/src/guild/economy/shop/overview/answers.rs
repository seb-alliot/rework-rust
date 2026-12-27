//! What this page answers, as sent in JSON.

use runique::prelude::Serialize;
use runique::prelude::serde_json::Value;

use crate::{WithRow, shop::settings::ShownShopSettings};

#[derive(Serialize)]
pub struct ListedShopItem {
    pub id: String,
    pub name: String,
    pub emoji: String,
    #[serde(rename = "type")]
    pub kind: String,
}

#[derive(Serialize)]
pub struct ListedChannel<'a> {
    pub id: &'a str,
    pub name: &'a str,
}

#[derive(Serialize)]
pub struct ListedRole<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub color: String,
    pub assignable: bool,
}

#[derive(Serialize)]
pub struct OverviewAnswer<'a> {
    pub settings: ShownShopSettings<'a>,
    pub channels: Vec<ListedChannel<'a>>,
    pub currency: OverviewCurrency,
    pub offers: Vec<WithRow<OfferSales>>,
    pub codes: Vec<Value>,
    pub pending: Vec<WithRow<OrderNames<'a>>>,
    pub recent: Vec<WithRow<OrderNames<'a>>>,
    pub items: Vec<ListedShopItem>,
    pub roles: Vec<ListedRole<'a>>,
}

#[derive(Serialize)]
pub struct OverviewCurrency {
    pub name: String,
    pub emoji: String,
}

/// What an offer sold lately.
#[derive(Serialize)]
pub struct OfferSales {
    pub sales30d: Sales,
}

#[derive(Clone, Copy, Default, Serialize)]
pub struct Sales {
    pub count: i64,
    pub revenue: i64,
}

/// Who an order is from and for.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrderNames<'a> {
    pub buyer_name: &'a str,
    pub recipient_name: &'a str,
}
