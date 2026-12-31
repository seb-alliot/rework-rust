//! What keeps an offer from a member. Its rules are about who receives it, who isn't
//! always the buyer.
use runique::chrono::TimeDelta;
use runique::prelude::*;
use runique::sea_orm::{Condition, DatabaseTransaction};

use super::{SOLD_OUT, UNAVAILABLE, bought, refused};
use crate::shop::ECONOMY;
use base_database::db::now;
use base_discord::{rights::reach::BotReach, server_content::server};
use entities_games::{
    shop_offer::{Model as Offer, ShopOfferKind},
    shop_order::{Column as Order, ShopOrderStatus},
    shop_subscription::{self as subscription, ShopSubscriptionStatus},
};
use entities_progression::member_level;
use guild_core::network::data_server_of;
use guild_progression::{
    is_running,
    levels::{LevelSettings, xp::LEVELING},
    refusals::Stopped,
};

const LIMIT: &str = "site_shop_err_limit";
const OWNED: &str = "site_shop_err_owned";
const SUBSCRIBED: &str = "site_shop_err_subscribed";

/// Beyond, what was paid is delivered or refunded: Discord answered, retries included.
const DELIVERY: TimeDelta = TimeDelta::minutes(5);

/// Before anything is paid. The stock, the balance and the past purchases are looked at
/// again while paying.
pub async fn check(db: &ADb, guild_id: &str, offer: &Offer, user_id: &str) -> Result<(), Stopped> {
    if !offer.enabled {
        return Err(refused(UNAVAILABLE));
    }
    if offer.stock.is_some_and(|stock| stock <= 0) {
        return Err(refused(SOLD_OUT));
    }
    let member = server::member(guild_id, user_id).await;
    let member = member.unwrap_or_else(|error| {
        tracing::warn!(%error, guild_id, user_id, "bénéficiaire d'un achat introuvable");
        Arc::new(None)
    });
    let Some(member) = (*member).as_ref() else {
        return Err(refused("site_shop_err_recipient"));
    };
    if !is_running(db, &offer.guild_id, ECONOMY).await? {
        return Err(refused("site_shop_closed"));
    }
    if offer.kind == ShopOfferKind::Xp && !is_running(db, &offer.guild_id, LEVELING).await? {
        return Err(refused(UNAVAILABLE));
    }

    let roles = offer.required_role_ids.as_deref().unwrap_or_default();
    if !roles.is_empty() && !roles.iter().any(|role_id| member.has_role(role_id)) {
        return Err(refused("site_shop_locked"));
    }
    if offer.min_level > 0 && level_of(db, guild_id, user_id).await? < i64::from(offer.min_level) {
        return Err(refused("site_shop_err_level"));
    }
    if offer.kind == ShopOfferKind::Subscription {
        last_end(db, offer, user_id).await?;
    }
    let role_id = offer.role_id.as_deref();
    if is_for_good(offer) && role_id.is_some_and(|role_id| member.has_role(role_id)) {
        return Err(refused(OWNED));
    }
    check_limit(db, offer, user_id).await?;

    if let Some(role_id) = role_id {
        let reach = BotReach::with_roles(guild_id, &[role_id]).await;
        if !reach.is_ok_and(|reach| reach.may_give(role_id)) {
            return Err(refused(UNAVAILABLE));
        }
    }
    Ok(())
}

/// While the purchase is paid: another one may have passed just before.
pub async fn check_past(
    transaction: &DatabaseTransaction,
    offer: &Offer,
    user_id: &str,
) -> Result<(), Stopped> {
    check_limit(transaction, offer, user_id).await?;
    let past = bought(&offer.id, user_id);
    if offer.kind == ShopOfferKind::Subscription {
        // The subscription is only written once delivered: what was bought since the last
        // one ended waits for the staff, or is being delivered.
        let mut under_way = past;
        if let Some(end) = last_end(transaction, offer, user_id).await? {
            under_way = under_way.filter(Order::CreatedAt.gt(end));
        }
        if under_way.count(transaction).await? > 0 {
            return Err(refused(SUBSCRIBED));
        }
    } else if is_for_good(offer) {
        // Delivered, it only counts while the member has the role: once lost, it is bought
        // again.
        let since = now() - DELIVERY;
        let under_way = Condition::any()
            .add(Order::Status.eq(ShopOrderStatus::Pending))
            .add(Order::CreatedAt.gt(since))
            .add(Order::DecidedAt.gt(since));
        if past.filter(under_way).count(transaction).await? > 0 {
            return Err(refused(OWNED));
        }
    }
    Ok(())
}

/// Whether the offer is a role nobody takes back.
fn is_for_good(offer: &Offer) -> bool {
    offer.kind == ShopOfferKind::Role && offer.duration_days.is_none()
}

async fn check_limit<C: ConnectionTrait>(
    db: &C,
    offer: &Offer,
    user_id: &str,
) -> Result<(), Stopped> {
    if let Some(most) = offer.per_member_limit {
        let count = bought(&offer.id, user_id).count(db).await?;
        if i64::try_from(count).is_ok_and(|count| count >= i64::from(most)) {
            return Err(refused(LIMIT));
        }
    }
    Ok(())
}

/// When the last subscription of the member to the offer ended, `None` without one.
/// Refused while it runs.
async fn last_end<C: ConnectionTrait>(
    db: &C,
    offer: &Offer,
    user_id: &str,
) -> Result<Option<NaiveDateTime>, Stopped> {
    let offer_id = offer.id.as_str();
    let last = search!(subscription::Entity => OfferId eq offer_id, UserId eq user_id)
        .into_select()
        .one(db)
        .await?;
    match last {
        Some(last) if last.status != ShopSubscriptionStatus::Ended => Err(refused(SUBSCRIBED)),
        last => Ok(last.and_then(|last| last.ended_at)),
    }
}

async fn level_of(db: &ADb, guild_id: &str, user_id: &str) -> Result<i64, DbErr> {
    let data_id = data_server_of(db, guild_id, member_level::Entity).await;
    let line = search!(member_level::Entity => GuildId eq data_id, UserId eq user_id)
        .first(db)
        .await?;
    let Some(line) = line else {
        return Ok(0);
    };
    let settings = LevelSettings::read(db, guild_id).await?;
    Ok(settings.curve.level_of(i64::from(line.xp)))
}
