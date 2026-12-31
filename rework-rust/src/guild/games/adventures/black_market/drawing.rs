//! The luck of the black market (`rpgBlackMarketPolicy.ts`): what each member is offered.
use runique::prelude::*;

use base_database::db::now;
use entities_games::{
    economy_config::Model as Settings, rpg_black_market_offer::ActiveModel, rpg_item::Model as Item,
};
use guild_rpg::chance::{SeededRng, js_numbers::rounded_i32};

const MOST_OFFERS: usize = 25;
const MOST_UNITS: i32 = 99;
/// In percent.
const MOST_DISCOUNT: i32 = 90;

/// Some of `items` at a cut price, frozen from now on.
pub(super) fn offers(
    mut items: Vec<Item>,
    settings: &Settings,
    opening_id: &str,
    user_id: &str,
) -> Vec<ActiveModel> {
    let count = usize::try_from(settings.black_market_offer_count).unwrap_or(0);
    let stock = Ord::clamp(settings.black_market_max_quantity, 1, MOST_UNITS);
    let discount = |set: i32| Ord::clamp(set, 1, MOST_DISCOUNT);
    let (one, other) = (
        discount(settings.black_market_discount_min),
        discount(settings.black_market_discount_max),
    );
    let mut luck = SeededRng::unguessable();
    for last in (1..items.len()).rev() {
        items.swap(last, luck.below(last + 1));
    }
    items.truncate(Ord::clamp(count, 1, MOST_OFFERS));
    let drawn_at = now();
    let offers = items.into_iter().map(|item| {
        let discount = luck.between(one, other);
        ActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            session_id: Set(opening_id.to_string()),
            user_id: Set(user_id.to_string()),
            item_id: Set(item.id),
            price: Set(cut_price(item.price, discount)),
            discount: Set(discount),
            stock: Set(stock),
            created_at: Set(drawn_at),
            ..Default::default()
        }
    });
    offers.collect()
}

/// Never free, whatever is taken off.
fn cut_price(price: i32, discount: i32) -> i32 {
    let kept = f64::from(100 - discount) / 100.0;
    Ord::max(1, rounded_i32(f64::from(price) * kept))
}
