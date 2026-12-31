//! Selling an item back to the shop.
use runique::sea_orm::TransactionTrait;

use super::parting::Parting;
use entities_games::rpg_item::Model as Item;
use guild_progression::{
    coins,
    players::{Character, Playing, bag::Bag},
    purses::Purse,
    refusals::{Refusal, Stopped},
};

/// The shop gives back half of what it asks.
pub const fn resale_price(item: &Item) -> i32 {
    item.price.div_euclid(2)
}

/// What is sold.
pub struct Sale<'a> {
    pub item_id: &'a str,
    /// The forged copy, `None` for a plain one.
    pub copy_id: Option<&'a str>,
    /// Refuses when fewer are owned: the button under a loot only sells that one, and not
    /// the one owned before once it is gone.
    pub least_owned: Option<i32>,
}

impl Parting for Sale<'_> {
    const WORN: &'static str = "rpg_err_sell_equipped";
    const ONLY_FORGED: &'static str = "rpg_err_sell_forged_only";

    fn item_id(&self) -> &str {
        self.item_id
    }

    fn copy_id(&self) -> Option<&str> {
        self.copy_id
    }
}

pub struct Sold {
    pub item: Item,
    pub price: i32,
    pub balance: i32,
}

impl Sale<'_> {
    pub async fn conclude(&self, player: &impl Playing) -> Result<Sold, Stopped> {
        if !player.settings().shop_enabled {
            return Err(Refusal::of("rpg_err_shop_disabled", &[]).into());
        }
        let known = player.player().await?;
        let transaction = player.db().begin().await?;
        let seller = known.hold(&transaction).await?;
        let owned = seller.held(&transaction, self.item_id).await?.quantity;
        if owned == 0 {
            return Err(Refusal::of("rpg_err_item_not_in_inventory", &[]).into());
        }
        if self.least_owned.is_some_and(|least| owned < least) {
            return Err(Refusal::of("rpg_err_copy_already_used", &[]).into());
        }
        let item = self.take_out(&transaction, &seller).await?;
        let price = resale_price(&item);
        let (data_id, user_id) = (player.data_id(), player.user_id());
        coins::give(&transaction, data_id, user_id, i64::from(price)).await?;
        transaction.commit().await?;
        player.count_coins(i64::from(price)).await;
        Ok(Sold {
            item,
            price,
            balance: seller.balance.saturating_add(price),
        })
    }
}
