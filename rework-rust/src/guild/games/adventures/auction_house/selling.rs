//! Putting a piece on the market, and taking it off.
use runique::{
    chrono::TimeDelta,
    prelude::{serde_json::Value, *},
    sea_orm::{DatabaseTransaction, TransactionTrait},
};

use super::{hold, hold_players, mark, rules::is_price_allowed, rules_of, show_on_site};
use base_database::db::now;
use entities_games::rpg_profile::Model as Player;
use entities_settings::marketplace_listing::{ActiveModel, Column, ListingStatus, ListingType};
use guild_economy::{
    formulaires::market_rules::PRICE,
    marketplace::{
        closing::{give_back, refund},
        listings::on_sale,
        notices::{self, News, Notice},
    },
};
use guild_progression::{
    players::{
        Character, Playing,
        bag::{Bag, Taken},
        copies::{Copies, Progression},
        slots::Wears,
    },
    refusals::{Refusal, Stopped},
};

/// What is put on sale. The prices are for all of it.
pub struct Lot<'a> {
    pub item_id: &'a str,
    /// The forged copy, sold alone; `None` for plain ones.
    pub copy_id: Option<&'a str>,
    pub quantity: i64,
    pub price: i64,
    pub kind: ListingType,
    /// At which price an auction ends at once.
    pub buyout: Option<i64>,
    pub hours: i64,
}

impl Lot<'_> {
    /// The quantity and the prices as they are written, or why they can't be.
    fn checked(&self) -> Result<(i32, i32, Option<i32>), Refusal> {
        let (least, most) = (i64::from(PRICE.0), i64::from(PRICE.1));
        let written = |price: i64| i32::try_from(price).ok().filter(|_| price <= most);
        let quantity = self.copy_id.map_or(self.quantity, |_| 1);
        let Some(quantity) = i32::try_from(quantity).ok().filter(|count| *count >= 1) else {
            return Err(if quantity < 1 {
                Refusal::of("mkt_err_quantity_min", &[])
            } else {
                Refusal::of("mkt_err_sell_not_enough_plain", &[])
            });
        };
        let Some(price) = written(self.price).filter(|_| self.price >= least) else {
            let values = [("min", least), ("max", most)];
            return Err(Refusal::counting("mkt_err_price_range", &values));
        };
        let Some(asked) = self.buyout.filter(|_| self.kind == ListingType::Auction) else {
            return Ok((quantity, price, None));
        };
        match written(asked).filter(|_| asked > self.price) {
            Some(buyout) => Ok((quantity, price, Some(buyout))),
            None => {
                let values = [("min", self.price + 1), ("max", most)];
                Err(Refusal::counting("mkt_err_buyout_range", &values))
            }
        }
    }

    /// Takes the pieces out of the bag: which item, and how it was worked on.
    async fn take_out(
        &self,
        transaction: &DatabaseTransaction,
        seller: &Player,
        quantity: i32,
    ) -> Result<(String, Progression), Stopped> {
        if let Some(copy_id) = self.copy_id {
            let taken = seller.take_copy(transaction, copy_id).await?;
            let taken = taken.ok_or_else(|| Refusal::of("rpg_err_copy_not_in_inventory", &[]))?;
            return Ok((taken.item.id, taken.progression));
        }
        if seller.free_plain(transaction, self.item_id).await? < quantity {
            let why = if seller.slot_of(self.item_id).is_some() {
                "mkt_err_sell_equipped"
            } else {
                "mkt_err_sell_not_enough_plain"
            };
            return Err(Refusal::of(why, &[]).into());
        }
        let taken = seller
            .take(transaction, self.item_id, quantity, Taken::Plain)
            .await?;
        match taken {
            Some(line) => Ok((line.item.id, Progression::default())),
            None => Err(Refusal::of("mkt_err_sell_not_enough", &[]).into()),
        }
    }
}

/// Puts the pieces on sale, taken out of the bag; gives the price of the whole.
pub async fn put_up(seller: &impl Playing, lot: Lot<'_>) -> Result<i32, Stopped> {
    let (quantity, price, buyout_price) = lot.checked()?;
    let (db, data_id) = (seller.db(), seller.data_id());
    let known = seller.player().await?;
    let transaction = db.begin().await?;
    let held = known.hold(&transaction).await?;
    let rules = rules_of(&transaction, data_id).await?;
    let mut prices = [Some(price), buyout_price].into_iter().flatten();
    if !prices.all(|price| is_price_allowed(i64::from(price), quantity, &rules)) {
        let values = [
            ("min", i64::from(rules.market_min_unit_price)),
            ("max", i64::from(rules.market_max_unit_price)),
        ];
        return Err(Refusal::counting("mkt_err_unit_price_range", &values).into());
    }
    let most = rules.market_max_listings;
    if most > 0 {
        let own = on_sale(data_id).filter(Column::SellerId.eq(seller.user_id()));
        if own.count(&transaction).await? >= u64::try_from(most).unwrap_or(0) {
            let values = [("max", i64::from(most))];
            return Err(Refusal::counting("mkt_err_too_many_listings", &values).into());
        }
    }
    let (item_id, progression) = lot.take_out(&transaction, &held, quantity).await?;
    if rules.market_blocked_item_ids.contains(&item_id) {
        return Err(Refusal::of("mkt_err_item_blocked", &[]).into());
    }
    let hours = lot
        .hours
        .clamp(1, i64::from(rules.market_max_duration_hours));
    let row = ActiveModel {
        guild_id: Set(data_id.to_string()),
        seller_id: Set(seller.user_id().to_string()),
        item_id: Set(item_id),
        quantity: Set(quantity),
        price: Set(price),
        kind: Set(lot.kind),
        buyout_price: Set(buyout_price),
        expires_at: Set(now() + TimeDelta::hours(hours)),
        upgrade: Set(progression.upgrade),
        enchants: Set(Value::Array(progression.enchantments)),
        ..Default::default()
    };
    let listing = row.insert(&transaction).await?;
    transaction.commit().await?;

    show_on_site(seller.guild_id());
    let told = vec![Notice::of(listing, News::Listed)];
    notices::tell(db, seller.guild_id(), data_id, told);
    Ok(price)
}

/// Takes one's own listing off the market: the item comes back, and the bid goes back.
pub async fn withdraw(seller: &impl Playing, listing_id: &str) -> Result<(), Stopped> {
    let (db, data_id) = (seller.db(), seller.data_id());
    let transaction = db.begin().await?;
    let listing = hold(&transaction, data_id, listing_id).await?;
    let own = listing.filter(|listing| listing.seller_id == seller.user_id());
    let listing = own.ok_or_else(|| Refusal::of("mkt_err_listing_missing", &[]))?;
    if listing.bidder_id.is_some()
        && rules_of(&transaction, data_id)
            .await?
            .market_lock_bid_auctions
    {
        return Err(Refusal::of("mkt_err_withdraw_has_bids", &[]).into());
    }
    let mut people = vec![listing.seller_id.as_str()];
    people.extend(listing.bidder_id.as_deref());
    hold_players(&transaction, data_id, people).await?;
    let is_refunded = refund(&transaction, &listing).await?;
    give_back(&transaction, &listing).await?;
    mark(&transaction, &listing, ListingStatus::Cancelled).await?;
    transaction.commit().await?;

    show_on_site(seller.guild_id());
    if is_refunded {
        let told = vec![Notice::of(listing, News::BidLost)];
        notices::tell(db, seller.guild_id(), data_id, told);
    }
    Ok(())
}
