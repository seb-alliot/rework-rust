//! The seller who comes and goes with rare items (`rpgBlackMarketService.ts`). The server
//! has one opening at a time; each member has their own offers, drawn when they first look.
pub mod cycle;
mod drawing;

use runique::{
    prelude::*,
    sea_orm::{DatabaseTransaction, TransactionTrait},
};
use sea_query::ExprTrait;

use crate::shops::Payers;
use base_database::db::now;
use entities_games::{
    economy_config::Model as Settings,
    rpg_black_market_offer::{Column, Entity, Model as Offer},
    rpg_black_market_session::{Entity as Openings, Model as Opening},
    rpg_item::{self as item, Column as ItemColumn, Entity as Items, Model as Item},
    rpg_profile::Model as Player,
};
use guild_economy::rewards::reward_checks::items_of;
use guild_progression::{
    objectives::Objectives,
    players::{Character, Playing, bag::Bag},
    purses::purchases::{Bought, Purchase},
    quests::Objective,
    refusals::{Refusal, Stopped},
};

pub enum Market {
    /// Turned off by the server.
    Off,
    /// Whether an opening is planned; its date is never told.
    Closed {
        is_planned: bool,
    },
    Open(Opening),
}

/// An offer made to one member, and its item.
pub type Offered = (Offer, Item);

const fn is_on(settings: &Settings) -> bool {
    settings.enabled && settings.black_market_enabled
}

async fn opening(db: &ADb, data_id: &str) -> Result<Option<Opening>, DbErr> {
    let now = now();
    search!(Openings =>
        GuildId eq data_id, OpensAt lte now, ClosesAt gt now, desc OpensAt)
    .first(db)
    .await
}

pub async fn market(player: &impl Playing) -> Result<Market, DbErr> {
    if !is_on(player.settings()) {
        return Ok(Market::Off);
    }
    let (db, data_id) = (player.db(), player.data_id());
    if let Some(opening) = opening(db, data_id).await? {
        return Ok(Market::Open(opening));
    }
    let to_come = search!(Openings => GuildId eq data_id, OpensAt gt now());
    let is_planned = to_come.first(db).await?.is_some();
    Ok(Market::Closed { is_planned })
}

/// What the member is offered, the cheapest first. An item taken off the black market
/// since, or whose module was turned off, leaves the offers without others being drawn.
pub async fn offers(player: &impl Playing, opening: &Opening) -> Result<Vec<Offered>, DbErr> {
    let payers = Payers::of(player).await?;
    let mut offers = drawn(player.db(), player.user_id(), opening).await?;
    if offers.is_empty() {
        draw(player, opening, payers).await?;
        offers = drawn(player.db(), player.user_id(), opening).await?;
    }
    offers.retain(|(_, item)| item.black_market_eligible && payers.pay_for(item));
    Ok(offers)
}

async fn drawn(
    db: &impl ConnectionTrait,
    user_id: &str,
    opening: &Opening,
) -> Result<Vec<Offered>, DbErr> {
    let offers = search!(Entity =>
        SessionId eq opening.id.as_str(), UserId eq user_id, asc Price)
    .into_select()
    .find_also_related(item::Entity)
    .all(db)
    .await?;
    let offers = offers.into_iter();
    Ok(offers
        .filter_map(|(offer, item)| Some((offer, item?)))
        .collect())
}

/// Draws the offers of a member, once: held meanwhile, opening the market twice at the same
/// moment doesn't give them two sets.
async fn draw(player: &impl Playing, opening: &Opening, payers: Payers) -> Result<(), DbErr> {
    let db = player.db();
    let mut items = Items::find()
        .filter(items_of(player.data_id()))
        .filter(ItemColumn::Purchasable.eq(true))
        .filter(ItemColumn::BlackMarketEligible.eq(true))
        .all(db)
        .await?;
    items.retain(|item| payers.pay_for(item));
    if items.is_empty() {
        return Ok(());
    }
    let known = player.player().await?;
    let transaction = db.begin().await?;
    known.hold(&transaction).await?;
    let user_id = player.user_id();
    if drawn(&transaction, user_id, opening).await?.is_empty() {
        let offers = drawing::offers(items, player.settings(), &opening.id, user_id);
        Entity::insert_many(offers)
            .exec_without_returning(&transaction)
            .await?;
    }
    transaction.commit().await
}

/// An offer being bought.
struct Deal<'a> {
    offer: &'a Offer,
    settings: &'a Settings,
}

impl Purchase for Deal<'_> {
    type Delivered = ();

    fn price(&self, _: &Player) -> i32 {
        self.offer.price
    }

    fn too_poor(&self, _: i32, price: i32) -> Refusal {
        let price = price.to_string();
        let values = [
            ("currency", self.settings.currency_name.as_str()),
            ("price", price.as_str()),
            ("emoji", self.settings.currency_emoji.as_str()),
        ];
        Refusal::of("rpg_err_black_market_funds", &values)
    }

    /// Counts the unit before it is paid: the last one can't be sold twice.
    async fn check(&self, transaction: &DatabaseTransaction, _: &Player) -> Result<(), Stopped> {
        let sold = Expr::col(Column::Purchased).add(1);
        let counted = Entity::update_many()
            .col_expr(Column::Purchased, sold)
            .filter(Column::Id.eq(self.offer.id.as_str()))
            .filter(Column::Purchased.lt(self.offer.stock))
            .exec(transaction)
            .await?;
        if counted.rows_affected == 0 {
            return Err(Refusal::of("rpg_err_black_market_sold_out", &[]).into());
        }
        Ok(())
    }

    async fn deliver(
        &self,
        transaction: &DatabaseTransaction,
        player: &Player,
    ) -> Result<(), Stopped> {
        Ok(player.put(transaction, &self.offer.item_id, 1).await?)
    }
}

/// Buys one unit of an offer: the offer and its item, then what was paid and what is left.
pub async fn buy(player: &impl Playing, offer_id: &str) -> Result<(Offered, Bought<()>), Stopped> {
    let settings = player.settings();
    let refused = |why| Stopped::from(Refusal::of(why, &[]));
    if !is_on(settings) {
        return Err(refused("rpg_err_black_market_disabled"));
    }
    let (db, data_id) = (player.db(), player.data_id());
    let Some(opening) = opening(db, data_id).await? else {
        return Err(refused("rpg_err_black_market_closed"));
    };
    let offered = Entity::find_by_id(offer_id)
        .find_also_related(item::Entity)
        .one(db)
        .await?
        .filter(|(offer, _)| offer.user_id == player.user_id() && offer.session_id == opening.id);
    let Some((offer, Some(item))) = offered else {
        return Err(refused("rpg_err_black_market_offer_invalid"));
    };
    let payers = Payers::of(player).await?;
    let is_of_server = item.guild_id.as_deref().is_none_or(|id| id == data_id);
    let is_for_sale = item.purchasable && item.black_market_eligible && is_of_server;
    if !is_for_sale || !payers.pay_for(&item) {
        return Err(refused("rpg_err_item_unavailable"));
    }
    let deal = Deal {
        offer: &offer,
        settings,
    };
    let bought = deal.buy(player).await?;
    player.count(Objective::BlackMarketPurchases, 1).await;
    let spent = i64::from(bought.price);
    player.count(Objective::CoinsSpent, spent).await;
    Ok(((offer, item), bought))
}
