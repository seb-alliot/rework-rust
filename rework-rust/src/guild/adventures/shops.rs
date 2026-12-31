//! The shop of the game: what is sold, bought and paid (`economyService.ts`,
//! `economyPolicy.ts`).
use runique::{prelude::*, sea_orm::DatabaseTransaction};

use crate::guilds::village;
use base_database::server_part::ServerPart;
use entities_games::{
    rpg_item::{Column as Item, Entity as Items, Model as ItemRow},
    rpg_profile::Model as Player,
};
use guild_economy::rewards::reward_checks::items_of;
use guild_progression::{
    clans::ServerClans,
    is_running,
    levels::xp::LEVELING,
    objectives::Objectives,
    players::{Playing, bag::Bag},
    purses::purchases::Purchase,
    quests::Objective,
    refusals::{Refusal, Stopped},
};
use guild_rpg::{chance::js_numbers::rounded_i32, characters::village::Perks};

/// The most of an item bought at once.
pub const MOST_AT_ONCE: i32 = 25;
/// The most a village takes off, whatever the server allows.
const MOST_DISCOUNT: f64 = 0.75;

/// Which modules pay what some items give. An item of a module that is off is neither
/// sold nor drunk: it would give nothing.
#[derive(Clone, Copy, Debug)]
pub struct Payers {
    levels: bool,
    clans: bool,
    raids: bool,
}

impl Payers {
    pub async fn of(player: &impl Playing) -> Result<Self, DbErr> {
        let (db, guild_id) = (player.db(), player.guild_id());
        let clans = ServerClans::of_server(db, guild_id).await?;
        let settings = player.settings();
        Ok(Self {
            levels: is_running(db, guild_id, LEVELING).await?,
            clans: clans.is_some_and(|clans| clans.clans_enabled && clans.clan_points_from_rpg),
            raids: settings.enabled && settings.raid_enabled,
        })
    }

    /// Whether all that the item gives would be paid.
    pub const fn pay_for(self, item: &ItemRow) -> bool {
        (item.level_xp_reward <= 0 || self.levels)
            && (item.clan_points_reward <= 0 || self.clans)
            && (item.raid_assault_bonus <= 0 || self.raids)
    }
}

/// All that is for sale, by type then by price.
pub async fn for_sale(player: &impl Playing) -> Result<Vec<ItemRow>, DbErr> {
    let payers = Payers::of(player).await?;
    let mut items = Items::find()
        .filter(items_of(player.data_id()))
        .filter(Item::Purchasable.eq(true))
        .order_by_asc(Item::Kind)
        .order_by_asc(Item::Price)
        .all(player.db())
        .await?;
    items.retain(|item| payers.pay_for(item));
    Ok(items)
}

/// What the village of their guild gives a player.
pub async fn village_perks(player: &impl Playing, known: &Player) -> Result<Perks, DbErr> {
    let guild_id = known.rpg_guild_id.as_deref();
    let Some(guild_id) = guild_id.filter(|_| player.settings().village_enabled) else {
        return Ok(Perks::default());
    };
    let built = village::built_by(player.db(), guild_id).await?;
    Ok(village::perks(player, &built))
}

/// The price once `discount`, a share from 0 to 1, is taken off: never free for it.
pub fn discounted(price: i32, discount: f64) -> i32 {
    if discount <= 0.0 {
        return price;
    }
    let kept = 1.0 - discount.min(MOST_DISCOUNT);
    Ord::max(1, rounded_i32(f64::from(price) * kept))
}

/// What a player leaves the shop with.
pub struct Receipt {
    pub item: ItemRow,
    pub quantity: i32,
    pub price: i32,
    pub balance: i32,
}

struct Basket<'a> {
    item: &'a ItemRow,
    quantity: i32,
    price: i32,
}

impl Purchase for Basket<'_> {
    type Delivered = ();

    fn price(&self, _: &Player) -> i32 {
        self.price
    }

    fn too_poor(&self, _: i32, price: i32) -> Refusal {
        Refusal::counting("rpg_err_shop_funds", &[("price", i64::from(price))])
    }

    async fn deliver(
        &self,
        transaction: &DatabaseTransaction,
        player: &Player,
    ) -> Result<(), Stopped> {
        let bought = player.put(transaction, &self.item.id, self.quantity);
        Ok(bought.await?)
    }
}

/// Buys an item, as many times as asked within [`MOST_AT_ONCE`]: the number comes from a
/// button, and proves nothing.
pub async fn buy(player: &impl Playing, item_id: &str, quantity: i32) -> Result<Receipt, Stopped> {
    if !player.settings().shop_enabled {
        return Err(Refusal::of("rpg_err_shop_disabled", &[]).into());
    }
    let quantity = Ord::clamp(quantity, 1, MOST_AT_ONCE);
    let payers = Payers::of(player).await?;
    let item = Items::find_by_id(item_id)
        .filter(items_of(player.data_id()))
        .filter(Item::Purchasable.eq(true))
        .one(player.db())
        .await?
        .filter(|item| payers.pay_for(item));
    let Some(item) = item else {
        return Err(Refusal::of("rpg_err_shop_item_unavailable", &[]).into());
    };
    let known = player.player().await?;
    let perks = village_perks(player, &known).await?;
    let unit_price = discounted(item.price, perks.shop_discount);
    let basket = Basket {
        item: &item,
        quantity,
        price: unit_price.saturating_mul(quantity),
    };
    let bought = basket.buy(player).await?;
    let (price, balance) = (bought.price, bought.balance);
    let bought = i64::from(quantity);
    player.count(Objective::ShopPurchases, bought).await;
    player.count(Objective::CoinsSpent, i64::from(price)).await;
    Ok(Receipt {
        item,
        quantity,
        price,
        balance,
    })
}
