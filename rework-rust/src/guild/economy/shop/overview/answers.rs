//! What this page answers, as sent in JSON.

use runique::prelude::Serialize;
use runique::prelude::serde_json::Value;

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
    pub settings: Value,
    pub channels: Vec<ListedChannel<'a>>,
    pub currency: OverviewCurrency,
    pub offers: Vec<Value>,
    pub codes: Vec<Value>,
    pub pending: Vec<Value>,
    pub recent: Vec<Value>,
    pub items: Vec<ListedShopItem>,
    pub roles: Vec<ListedRole<'a>>,
}

#[derive(Serialize)]
pub struct OverviewCurrency {
    pub name: String,
    pub emoji: String,
}
