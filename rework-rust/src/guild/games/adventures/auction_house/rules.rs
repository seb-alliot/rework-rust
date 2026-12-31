//! The figures of the market (`marketplacePolicy.ts`).
use runique::{chrono::TimeDelta, prelude::*};

use base_database::db::now;
use entities_games::rpg_item::Model as Item;
use entities_settings::{marketplace_listing::Model, marketplace_transaction as sale};
use guild_economy::{formulaires::market_rules::PRICE, marketplace::settings::MarketSettings};

/// The sales a suggested price is drawn from.
const RECENT: TimeDelta = TimeDelta::days(30);
const MOST_SALES: u64 = 50;

/// What the market keeps of a sale, rounded down: never more than the share shown.
pub(super) fn tax_on(price: i32, rules: &MarketSettings) -> i32 {
    let share = i64::from(price) * i64::from(rules.marketplace_tax_percent) / 100;
    i32::try_from(share).unwrap_or(price)
}

/// The least offer: above the first price, then above the last bid by the step of the
/// server, one coin at least.
pub fn minimum_bid(listing: &Model, rules: &MarketSettings) -> i32 {
    match listing.current_bid.filter(|bid| *bid != 0) {
        None => listing.price.saturating_add(1),
        Some(bid) => {
            let step = i64::from(bid) * i64::from(rules.market_bid_step_percent);
            let step = i32::try_from((step + 99) / 100).unwrap_or(i32::MAX);
            bid.saturating_add(Ord::max(1, step))
        }
    }
}

/// The end of an auction after a bid: later when it comes at the last moment, never sooner.
pub(super) fn end_after_bid(listing: &Model, rules: &MarketSettings) -> NaiveDateTime {
    let guaranteed = TimeDelta::minutes(i64::from(rules.market_anti_snipe_min));
    Ord::max(listing.expires_at, now() + guaranteed)
}

/// Whether each item is sold within the prices of the server, `price` being for all.
pub(super) fn is_price_allowed(price: i64, quantity: i32, rules: &MarketSettings) -> bool {
    let quantity = i64::from(quantity);
    let least = i64::from(rules.market_min_unit_price) * quantity;
    let most = i64::from(rules.market_max_unit_price) * quantity;
    (least..=most).contains(&price)
}

/// What to ask for one item.
pub struct Suggested {
    pub unit_price: i32,
    /// How many sales it is drawn from; none, it comes from the shop.
    pub sales: usize,
}

/// The mean of the last sales of the item at the same level. Without any, the price of the
/// shop, a quarter more for each level: a `+5` isn't worth a new one.
pub async fn suggested_price(
    db: &ADb,
    data_id: &str,
    item: &Item,
    upgrade: i32,
) -> Result<Suggested, DbErr> {
    let sales: Vec<(i32, i32)> = search!(sale::Entity =>
        GuildId eq data_id,
        ItemId eq item.id.as_str(),
        Upgrade eq upgrade,
        CreatedAt gte (now() - RECENT),
        desc CreatedAt)
    .limit(MOST_SALES)
    .into_select()
    .select_only()
    .columns([sale::Column::Price, sale::Column::Quantity])
    .into_tuple()
    .all(db)
    .await?;
    let sum = |of: fn(&(i32, i32)) -> i32| -> i64 {
        sales
            .iter()
            .map(|sale| i64::from(Ord::max(0, of(sale))))
            .sum()
    };
    let (total, quantity) = (sum(|sale| sale.0), sum(|sale| sale.1));
    let (price, sales) = if quantity > 0 {
        ((2 * total + quantity) / (2 * quantity), sales.len())
    } else {
        let quarters = 4 + i64::from(Ord::max(0, upgrade));
        ((i64::from(Ord::max(0, item.price)) * quarters + 2) / 4, 0)
    };
    let price = i32::try_from(price).unwrap_or(i32::MAX);
    Ok(Suggested {
        unit_price: Ord::max(PRICE.0, price),
        sales,
    })
}
