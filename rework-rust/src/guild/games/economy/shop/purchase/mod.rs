//! Buying an offer of the shop, for oneself or for another member (`shopService.ts`,
//! `purchaseShopOffer`).
//!
//! All that is paid is settled in one transaction; what was bought is given after. When it
//! can't be, the member has their coins back.
mod offer_conditions;
mod promotion;

use runique::{
    prelude::*,
    sea_orm::{DatabaseTransaction, Select},
};
use sea_query::{ExprTrait, Func, Query};

use super::{
    is_open,
    orders::{
        NOT_DELIVERED, completed, delivery, refund, tell_visitors,
        told::{News, Told},
    },
    renewals::RENEWAL,
};
use base_database::db::short_id;
use base_writing::{format::is_discord_id, sent_values::cut_text};
use entities_games::{
    rpg_profile::Model as Player,
    shop_offer::{self as offer, Model as Offer},
    shop_order::{self as order, Model as Order, ShopOfferKind, ShopOrderStatus},
    shop_settings,
};
use guild_core::network::data_server_of;
use guild_progression::{
    players::Playing,
    purses::purchases::Purchase,
    refusals::{Refusal, Stopped},
};
use promotion::Promotion;

const LONGEST_NOTE: usize = 500;
const UNAVAILABLE: &str = "site_shop_err_unavailable";
const SOLD_OUT: &str = "site_shop_rule_sold_out";

/// What a member asks the shop for.
#[derive(Default)]
pub struct Asked<'a> {
    pub offer_id: &'a str,
    /// Who it is for, when it isn't for them.
    pub recipient_id: Option<&'a str>,
    /// Empty without one, like the note.
    pub code: &'a str,
    /// What they tell the staff.
    pub note: &'a str,
}

fn refused(text: &'static str) -> Stopped {
    Refusal::of(text, &[]).into()
}

/// Gives the order, delivered or waiting for the staff.
pub async fn buy(buyer: &impl Playing, asked: &Asked<'_>) -> Result<Order, Stopped> {
    let (engine, db) = (buyer.engine(), buyer.db());
    let (guild_id, buyer_id) = (buyer.guild_id(), buyer.user_id());
    let data_id = data_server_of(db, guild_id, shop_settings::Entity).await;
    let settings = shop_settings::Entity::find_by_id(data_id.as_str())
        .one(db)
        .await?;
    if !is_open(settings.as_ref()) {
        return Err(refused("site_shop_closed"));
    }
    let offer = search!(offer::Entity => Id eq asked.offer_id, GuildId eq data_id.as_str())
        .first(db)
        .await?
        .ok_or_else(|| refused(UNAVAILABLE))?;
    let recipient_id = asked.recipient_id.unwrap_or(buyer_id);
    if recipient_id != buyer_id && !offer.giftable {
        return Err(refused("site_shop_err_not_giftable"));
    }
    if !is_discord_id(recipient_id) {
        return Err(refused("site_shop_err_recipient"));
    }
    offer_conditions::check(db, guild_id, &offer, recipient_id).await?;

    let note = asked.note.trim();
    let basket = Basket {
        offer: &offer,
        promotion: Promotion::typed(db, &offer, buyer_id, asked.code).await?,
        buyer_id,
        recipient_id,
        note: Some(cut_text(note, LONGEST_NOTE)).filter(|note| !note.is_empty()),
    };
    let order = basket.buy(buyer).await?.delivered;

    let news = if offer.requires_approval {
        tell_visitors(guild_id, &order);
        News::ToApprove
    } else {
        if let Err(error) = delivery::deliver(engine, guild_id, &offer, &order).await {
            let order_id = order.id.as_str();
            tracing::warn!(?error, guild_id, order_id, "achat non livré, remboursé");
            refund(db, &order, ShopOrderStatus::Completed, NOT_DELIVERED, None).await?;
            return Err(refused("site_shop_err_delivery"));
        }
        completed(guild_id, &order);
        News::Sold
    };
    let told = Told {
        guild_id: guild_id.to_string(),
        order: order.clone(),
        news,
    };
    told.in_background(engine);
    Ok(order)
}

/// What was bought of an offer for a member, without the periods of their subscription nor
/// what was refused.
fn bought(offer_id: &str, recipient_id: &str) -> Select<order::Entity> {
    search!(order::Entity =>
        OfferId eq offer_id, RecipientId eq recipient_id, Source ne RENEWAL,
        Status ne ShopOrderStatus::Refused)
    .into_select()
}

struct Basket<'a> {
    offer: &'a Offer,
    promotion: Option<Promotion>,
    buyer_id: &'a str,
    recipient_id: &'a str,
    note: Option<&'a str>,
}

impl Basket<'_> {
    /// One purchase at a time for an offer and who it is for: two at once would both pass
    /// under the limit.
    async fn wait_turn(&self, transaction: &DatabaseTransaction) -> Result<(), DbErr> {
        let name = format!("shop:{}:{}", self.offer.id, self.recipient_id);
        let name = Func::cust("hashtext").arg(name);
        let lock = Func::cust("pg_advisory_xact_lock").arg(name);
        transaction
            .execute(&Query::select().expr(lock).to_owned())
            .await?;
        Ok(())
    }

    async fn take_from_stock(&self, transaction: &DatabaseTransaction) -> Result<(), Stopped> {
        if self.offer.stock.is_none() {
            return Ok(());
        }
        let stock = offer::Column::Stock;
        let taken = offer::Entity::update_many()
            .col_expr(stock, Expr::col(stock).sub(1))
            .filter(offer::Column::Id.eq(self.offer.id.as_str()))
            .filter(stock.gt(0))
            .exec(transaction)
            .await?;
        if taken.rows_affected == 0 {
            return Err(refused(SOLD_OUT));
        }
        Ok(())
    }

    fn kind(&self) -> ShopOfferKind {
        use offer::ShopOfferKind as Kind;

        match self.offer.kind {
            Kind::Role => ShopOfferKind::Role,
            Kind::Item => ShopOfferKind::Item,
            Kind::Xp => ShopOfferKind::Xp,
            Kind::Subscription => ShopOfferKind::Subscription,
            Kind::Custom => ShopOfferKind::Custom,
        }
    }
}

impl Purchase for Basket<'_> {
    type Delivered = Order;

    fn price(&self, _: &Player) -> i32 {
        let price = self.offer.price;
        self.promotion
            .as_ref()
            .map_or(price, |promotion| promotion.lowered(price))
    }

    fn too_poor(&self, _: i32, _: i32) -> Refusal {
        Refusal::of("site_shop_err_funds", &[])
    }

    async fn check(&self, transaction: &DatabaseTransaction, _: &Player) -> Result<(), Stopped> {
        self.wait_turn(transaction).await?;
        offer_conditions::check_past(transaction, self.offer, self.recipient_id).await?;
        self.take_from_stock(transaction).await?;
        if let Some(promotion) = &self.promotion {
            promotion.take_use(transaction, self.buyer_id).await?;
        }
        Ok(())
    }

    /// Only the order: what it gives comes once it is paid for good.
    async fn deliver(
        &self,
        transaction: &DatabaseTransaction,
        player: &Player,
    ) -> Result<Order, Stopped> {
        let offer = self.offer;
        let status = if offer.requires_approval {
            ShopOrderStatus::Pending
        } else {
            ShopOrderStatus::Completed
        };
        let order = order::ActiveModel {
            // The page of the orders carries it, and takes no dashes.
            id: Set(short_id()),
            guild_id: Set(offer.guild_id.clone()),
            offer_id: Set(Some(offer.id.clone())),
            offer_name: Set(offer.name.clone()),
            kind: Set(self.kind()),
            buyer_id: Set(self.buyer_id.to_string()),
            recipient_id: Set(self.recipient_id.to_string()),
            price: Set(Ord::max(0, self.price(player))),
            list_price: Set(offer.price),
            promo_code_id: Set(self.promotion.as_ref().map(|used| used.id().to_string())),
            status: Set(status),
            source: Set("discord".to_string()),
            note: Set(self.note.map(str::to_string)),
            ..Default::default()
        };
        Ok(order.insert(transaction).await?)
    }
}
