//! What an order gives: a role, for good or for a time, a subscription, an
//! item of the game or XP. A service is left to the staff.
use runique::chrono::TimeDelta;
use runique::prelude::*;
use runique::sea_orm::ActiveValue::Unchanged;

use crate::{in_words_of_bot, shop::refused};
use base_database::db::{create_or_change, now, short_id};
use base_discord::{members::roles, server_content::server};
use base_web::response::Failure;
use base_writing::sent_values::cut_text;
use entities_games::{
    shop_offer::{Model as Offer, ShopOfferKind},
    shop_order::Model as Order,
    shop_role_grant as grant,
    shop_subscription::{self as subscription, ShopSubscriptionStatus},
};
use guild_core::language::spoken_on;
use guild_progression::{
    belongings::give_item,
    levels::{
        reward_roles::is_given_by_itself,
        xp::{self, Given},
    },
};

/// The longest reason Discord writes in its log.
const LONGEST_REASON: usize = 512;
const USUAL_PERIOD: i32 = 30;

/// Gives what was bought to who it is for.
pub async fn deliver(
    engine: &AEngine,
    guild_id: &str,
    offer: &Offer,
    order: &Order,
) -> Result<(), Failure> {
    let db = &engine.db;
    let user_id = order.recipient_id.as_str();
    match offer.kind {
        ShopOfferKind::Role => {
            let role_id = give_role(db, guild_id, offer, user_id).await?;
            if let Some(days) = offer.duration_days.filter(|days| *days > 0) {
                extend(db, guild_id, order, role_id, days).await?;
            }
        }
        ShopOfferKind::Subscription => {
            let role_id = give_role(db, guild_id, offer, user_id).await?;
            subscribe(db, offer, order, role_id).await?;
        }
        ShopOfferKind::Item => {
            let item_id = offer.item_id.as_deref().unwrap_or_default();
            let given = give_item(db, &order.guild_id, user_id, item_id, offer.quantity).await?;
            if !given {
                return Err(impossible("item_missing"));
            }
        }
        ShopOfferKind::Xp => {
            let amount = i64::from(offer.quantity);
            let given = xp::give(engine, guild_id, user_id, amount, Given::default()).await?;
            if given.is_none() {
                return Err(impossible("leveling_disabled"));
            }
        }
        ShopOfferKind::Custom => {}
    }
    Ok(())
}

fn impossible(code: &str) -> Failure {
    refused(StatusCode::BAD_REQUEST, code)
}

/// Gives the role of the offer, unless it makes an administrator: that isn't
/// for sale.
async fn give_role<'a>(
    db: &ADb,
    guild_id: &str,
    offer: &'a Offer,
    user_id: &str,
) -> Result<&'a str, Failure> {
    let closed = || impossible("role_unmanageable");
    let role_id = offer.role_id.as_deref().ok_or_else(closed)?;
    let server = server::server(guild_id).await?;
    let is_for_sale = (*server)
        .as_ref()
        .is_some_and(|server| is_given_by_itself(server, role_id));
    if !is_for_sale {
        return Err(closed());
    }
    let lang = spoken_on(db, guild_id).await;
    let named = [("name", offer.name.as_str())];
    let reason = in_words_of_bot(&lang, "x9_shop_reason_offer", &named);
    roles::give(
        guild_id,
        user_id,
        role_id,
        cut_text(&reason, LONGEST_REASON),
    )
    .await?;
    Ok(role_id)
}

/// Keeps a role `days` more: bought again, it lasts longer instead of being
/// counted twice. The bot takes it back once it is over.
async fn extend(
    db: &ADb,
    guild_id: &str,
    order: &Order,
    role_id: &str,
    days: i32,
) -> Result<(), DbErr> {
    let user_id = order.recipient_id.as_str();
    let running = search!(grant::Entity =>
        GuildId eq guild_id, UserId eq user_id, RoleId eq role_id, RemovedAt isnull,
        desc ExpiresAt)
    .first(db)
    .await?;
    let from = running
        .as_ref()
        .map_or_else(now, |running| Ord::max(running.expires_at, now()));
    let mut row = grant::ActiveModel {
        order_id: Set(Some(order.id.clone())),
        expires_at: Set(from + TimeDelta::days(i64::from(days))),
        ..Default::default()
    };
    if let Some(running) = running {
        row.id = Unchanged(running.id);
        row.update(db).await?;
    } else {
        row.guild_id = Set(guild_id.to_string());
        row.user_id = Set(user_id.to_string());
        row.role_id = Set(role_id.to_string());
        row.insert(db).await?;
    }
    Ok(())
}

/// Opens the subscription, or opens again one that had ended.
async fn subscribe(db: &ADb, offer: &Offer, order: &Order, role_id: &str) -> Result<(), DbErr> {
    let days = offer.duration_days.unwrap_or(USUAL_PERIOD);
    let row = subscription::ActiveModel {
        // The button that ends it carries it, and takes no dashes.
        id: Set(short_id()),
        guild_id: Set(order.guild_id.clone()),
        offer_id: Set(offer.id.clone()),
        user_id: Set(order.recipient_id.clone()),
        role_id: Set(role_id.to_string()),
        price: Set(offer.price),
        period_days: Set(days),
        status: Set(ShopSubscriptionStatus::Active),
        next_charge_at: Set(now() + TimeDelta::days(i64::from(days))),
        grace_until: Set(None),
        cancel_at_period_end: Set(false),
        ended_at: Set(None),
        ..Default::default()
    };
    let key = [subscription::Column::OfferId, subscription::Column::UserId];
    create_or_change(db, row, &key).await?;
    Ok(())
}
