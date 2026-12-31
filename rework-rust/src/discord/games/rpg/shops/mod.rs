//! The shop and the black market of the game.
pub mod black_market;
mod sheet;
pub mod shop;
mod stall;

pub use self::{black_market::BlackMarketScreen, shop::ShopScreen};

use self::sheet::ItemForSale;
use discord_game_screens::{Route, Screen, Seat};
use discord_shared::{checks::failures::Failed, sending::calls::ComponentCall};
use guild_adventures::{black_market::buy as buy_offer, shops::buy};
use guild_progression::refusals::Stopped;

/// What `rpg:nav:` calls them.
pub const SHOP: &str = "shop";
pub const BLACK_MARKET: &str = "blackmarket";
const BUY: &str = "shopbuy";
const BUY_OFFER: &str = "bmbuy";
const CATEGORY: &str = "shopcat";
const OPEN: &str = "shopopen";

/// `false` for a button that is about neither.
pub async fn pressed(
    seat: &Seat<'_>,
    pressed: &ComponentCall,
    route: &Route<'_>,
) -> Result<bool, Failed> {
    let chosen = pressed.values.first().map(String::as_str);
    let item_id = route.part(0).unwrap_or_default();
    let at = |first: usize| ShopScreen::at(route.part(first), route.number(first + 1));
    match (route.action, route.part(0)) {
        ("nav", Some(SHOP)) => at(1).show(seat).await?,
        ("nav", Some(BLACK_MARKET)) => BlackMarketScreen.show(seat).await?,
        (CATEGORY, _) => ShopScreen::at(chosen, 0).show(seat).await?,
        (OPEN, _) => at(1).with_item(item_id).show(seat).await?,
        // The shop has no such menu any more, but the messages already sent do.
        ("shopitem", _) => {
            let sheet = at(0).with_item(chosen.unwrap_or_default());
            sheet.show(seat).await?;
        }
        (BUY, _) => {
            let done = bought(seat, item_id, route.number(1)).await;
            at(2).with_item(item_id).show_done(seat, done).await?;
        }
        (BUY_OFFER, _) => {
            let done = seized(seat, chosen.unwrap_or_default()).await;
            BlackMarketScreen.show_done(seat, done).await?;
        }
        _ => return Ok(false),
    }
    Ok(true)
}

impl ShopScreen {
    /// The sheet of an item, which leads back here.
    fn with_item(self, item_id: &str) -> ItemForSale<'_> {
        ItemForSale {
            item_id,
            back: self,
        }
    }
}

async fn bought(seat: &Seat<'_>, item_id: &str, quantity: i32) -> Result<String, Stopped> {
    let receipt = buy(seat, item_id, quantity).await?;
    let told = seat.said_with(
        "rpg_shop_bought_bulk",
        &[
            ("item", &receipt.item.name),
            ("qty", &receipt.quantity.to_string()),
            ("price", &receipt.price.to_string()),
            ("balance", &receipt.balance.to_string()),
        ],
    );
    Ok(told.replace("**", ""))
}

async fn seized(seat: &Seat<'_>, offer_id: &str) -> Result<String, Stopped> {
    let ((offer, item), bought) = buy_offer(seat, offer_id).await?;
    Ok(seat.said_with(
        "rpg_blackmarket_buy_success",
        &[
            ("emoji", &item.emoji),
            ("item", &item.name),
            ("price", &bought.price.to_string()),
            ("discount", &offer.discount.to_string()),
            ("balance", &bought.balance.to_string()),
        ],
    ))
}
