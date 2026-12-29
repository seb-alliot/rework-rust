//! What the routes of the market answer, as `guild_economy::marketplace` writes it.
use runique::prelude::*;

use guild_economy::marketplace::settings::MarketSettings;
use tools::writing::translated_texts::without_custom_emoji;

/// `/marketplace`
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub active_listings: i64,
    pub total_transactions: i64,
    pub total_volume: i64,
    pub total_tax: i64,
}

/// `/marketplace/listings` and `/marketplace/history`: a page of them.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Lines<T> {
    pub rows: Vec<T>,
    pub total: u64,
    pub page_size: u64,
    pub members: People,
}

pub type People = HashMap<String, Person>;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Person {
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
}

/// An item, and how many times it was forged.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Copy {
    item_id: String,
    upgrade: i64,
    /// `None` for one deleted since.
    item: Option<Item>,
}

#[derive(Deserialize)]
pub struct Item {
    pub id: String,
    name: String,
    emoji: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Listing {
    #[serde(flatten)]
    pub copy: Copy,
    pub id: String,
    pub seller_id: String,
    pub quantity: i64,
    pub price: i64,
    #[serde(rename = "type")]
    pub kind: String,
    pub current_bid: Option<i64>,
    pub bidder_id: Option<String>,
    pub buyout_price: Option<i64>,
    pub expires_at: DateTime<Utc>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sale {
    #[serde(flatten)]
    pub copy: Copy,
    pub seller_id: String,
    pub buyer_id: String,
    pub quantity: i64,
    pub price: i64,
    pub tax: Option<i64>,
    pub created_at: DateTime<Utc>,
}

/// `/marketplace/stats`
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Statistics {
    pub days: u64,
    /// More sales than what is read of a period.
    pub truncated: bool,
    pub sales: i64,
    pub volume: i64,
    pub tax: i64,
    pub daily: Vec<Day>,
    pub top_items: Vec<TopItem>,
    pub top_sellers: Vec<TopSeller>,
    pub suspicious_prices: Vec<FarPrice>,
    pub suspicious_pairs: Vec<OftenTogether>,
    pub members: People,
}

#[derive(Deserialize)]
pub struct Day {
    pub date: String,
    pub volume: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TopItem {
    #[serde(flatten)]
    pub copy: Copy,
    pub quantity: i64,
    pub unit_price: i64,
    /// `None` for one that wasn't sold the period before.
    pub trend_percent: Option<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TopSeller {
    pub user_id: String,
    pub sales: i64,
    pub volume: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FarPrice {
    #[serde(flatten)]
    pub copy: Copy,
    pub seller_id: String,
    pub buyer_id: String,
    pub created_at: DateTime<Utc>,
    pub unit_price: i64,
    pub median_price: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OftenTogether {
    pub member_ids: [String; 2],
    pub sales: i64,
    pub volume: i64,
}

/// `/marketplace/settings`
#[derive(Deserialize)]
pub struct Rules {
    pub config: MarketSettings,
    pub items: Vec<Item>,
}

impl Item {
    /// `⚔️ Sword`: an emoji of the server has no image where this is written.
    pub fn shown_name(&self) -> String {
        let emoji = without_custom_emoji(&self.emoji);
        format!("{emoji} {}", self.name).trim().to_string()
    }
}

impl Copy {
    /// `⚔️ Sword +2`
    pub fn shown_name(&self) -> String {
        let name = self.item.as_ref().map(Item::shown_name);
        let name = name.unwrap_or_else(|| self.item_id.clone());
        if self.upgrade > 0 {
            format!("{name} +{}", self.upgrade)
        } else {
            name
        }
    }
}
