//! The subscriptions: charged at the end of each period, kept a few days when the member
//! can't pay, ended after.
use runique::chrono::TimeDelta;
use runique::prelude::*;
use runique::sea_orm::{ActiveValue::Unchanged, DatabaseTransaction};

use super::{
    Failure, Holder, ServerShop, ShopSubscriptionStatus, Subscription, grant, homes::is_on,
    refresh_site, subscription,
};
use crate::shop::orders::told::Currency;
use base_database::db::{now, short_id};
use entities_games::{
    rpg_profile::Model as Player,
    shop_offer::{self as offer, Model as Offer},
    shop_order::{self as order, ShopOfferKind, ShopOrderStatus},
};
use guild_progression::{
    players::Member,
    purses::purchases::Purchase,
    refusals::{Refusal, Stopped},
};

/// Where the orders of the next periods come from.
pub(in crate::shop) const RENEWAL: &str = "renewal";

const ENDED: &str = "shop_notify_sub_ended_body";
const UNPAID: &str = "shop_notify_sub_unpaid_body";

/// Has the subscription of the member end with the period they paid, or go on after all.
/// `false` when they have no such one running.
pub async fn set_ending(
    db: &ADb,
    data_id: &str,
    user_id: &str,
    subscription_id: &str,
    is_ending: bool,
) -> Result<bool, DbErr> {
    let changed = subscription::Entity::update_many()
        .set(subscription::ActiveModel {
            cancel_at_period_end: Set(is_ending),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(subscription::Column::Id.eq(subscription_id))
        .filter(subscription::Column::GuildId.eq(data_id))
        .filter(subscription::Column::UserId.eq(user_id))
        .filter(subscription::Column::Status.ne(ShopSubscriptionStatus::Ended))
        .exec(db)
        .await?;
    Ok(changed.rows_affected > 0)
}

impl ServerShop<'_> {
    pub(super) async fn renew(&self, due: &Subscription) -> Result<(), Failure> {
        let holder = self.holder(&due.user_id, &due.role_id).await?;
        let offer = offer::Entity::find_by_id(due.offer_id.as_str())
            .one(&self.engine.db)
            .await?;
        let Some(offer) = offer else {
            return self.end(&holder, due, "", ENDED).await;
        };
        // Who left doesn't have the role any more: they aren't charged.
        if due.cancel_at_period_end || !is_on(holder.guild_id, holder.user_id).await? {
            return self.end(&holder, due, &offer.name, ENDED).await;
        }
        if !self.is_open {
            return Ok(());
        }
        let member = Member {
            engine: self.engine,
            guild_id: holder.guild_id,
            user_id: holder.user_id,
            settings: &self.currency,
        };
        let period = NextPeriod { due, offer: &offer };
        match period.buy(&member).await {
            Ok(_) => {
                refresh_site(holder.guild_id, holder.user_id);
                Ok(())
            }
            Err(Stopped::Refused(_)) => self.wait_for_coins(&holder, due, &offer.name).await,
            Err(Stopped::Database(error)) => Err(error.into()),
        }
    }

    /// Leaves the member a few days to find the coins, then ends the subscription.
    async fn wait_for_coins(
        &self,
        holder: &Holder<'_>,
        due: &Subscription,
        name: &str,
    ) -> Result<(), Failure> {
        if due.status == ShopSubscriptionStatus::Grace {
            return if due.grace_until.is_some_and(|until| until <= now()) {
                self.end(holder, due, name, UNPAID).await
            } else {
                Ok(())
            };
        }
        if self.grace_days <= 0 {
            return self.end(holder, due, name, UNPAID).await;
        }
        let until = now() + TimeDelta::days(i64::from(self.grace_days));
        subscription::ActiveModel {
            id: Unchanged(due.id.clone()),
            status: Set(ShopSubscriptionStatus::Grace),
            grace_until: Set(Some(until)),
            ..Default::default()
        }
        .update(&self.engine.db)
        .await?;
        let price = self.currency.amount(due.price);
        let date = until.format("%d/%m/%Y").to_string();
        let values = [
            ("price", price.as_str()),
            ("date", date.as_str()),
            // Last: what a name holds isn't read as a place to fill.
            ("name", name),
        ];
        let (title, body) = ("shop_notify_sub_grace_title", "shop_notify_sub_grace_body");
        self.tell(holder, title, body, &values).await;
        Ok(())
    }

    /// The role goes first: Discord out of reach, the subscription is still there the next
    /// time to take it back.
    async fn end(
        &self,
        holder: &Holder<'_>,
        due: &Subscription,
        name: &str,
        why: &str,
    ) -> Result<(), Failure> {
        let db = &self.engine.db;
        // Bought for a time too, the role stays until then.
        let is_kept = search!(grant::Entity =>
            GuildId in (self.servers), UserId eq holder.user_id, RoleId eq holder.role_id,
            RemovedAt isnull, ExpiresAt gt now())
        .count(db)
        .await?
            > 0;
        if !is_kept {
            self.take_role(holder, "x9_shop_reason_sub_ended").await?;
        }
        subscription::ActiveModel {
            id: Unchanged(due.id.clone()),
            status: Set(ShopSubscriptionStatus::Ended),
            ended_at: Set(Some(now())),
            grace_until: Set(None),
            ..Default::default()
        }
        .update(db)
        .await?;
        let title = "shop_notify_sub_ended_title";
        self.tell(holder, title, why, &[("name", name)]).await;
        Ok(())
    }
}

/// One more period of a subscription.
struct NextPeriod<'a> {
    due: &'a Subscription,
    offer: &'a Offer,
}

impl Purchase for NextPeriod<'_> {
    type Delivered = ();

    fn price(&self, _: &Player) -> i32 {
        self.due.price
    }

    fn too_poor(&self, _: i32, _: i32) -> Refusal {
        Refusal::of("site_shop_err_funds", &[])
    }

    async fn deliver(
        &self,
        transaction: &DatabaseTransaction,
        player: &Player,
    ) -> Result<(), Stopped> {
        let Self { due, offer } = self;
        let from = Ord::max(now(), due.next_charge_at);
        let renewed = subscription::Entity::update_many()
            .set(subscription::ActiveModel {
                status: Set(ShopSubscriptionStatus::Active),
                grace_until: Set(None),
                next_charge_at: Set(from + TimeDelta::days(i64::from(due.period_days))),
                updated_at: Set(now()),
                ..Default::default()
            })
            .filter(subscription::Column::Id.eq(due.id.as_str()))
            .filter(subscription::Column::NextChargeAt.eq(due.next_charge_at))
            .filter(subscription::Column::CancelAtPeriodEnd.eq(false))
            .exec(transaction)
            .await?;
        // Ended by the member at this very moment: nothing is paid, and the next time ends it.
        if renewed.rows_affected == 0 {
            return Err(DbErr::RecordNotUpdated.into());
        }
        order::ActiveModel {
            id: Set(short_id()),
            guild_id: Set(player.guild_id.clone()),
            offer_id: Set(Some(offer.id.clone())),
            offer_name: Set(offer.name.clone()),
            kind: Set(ShopOfferKind::Subscription),
            buyer_id: Set(due.user_id.clone()),
            recipient_id: Set(due.user_id.clone()),
            price: Set(due.price),
            list_price: Set(due.price),
            status: Set(ShopOrderStatus::Completed),
            source: Set(RENEWAL.to_string()),
            ..Default::default()
        }
        .insert(transaction)
        .await?;
        Ok(())
    }
}
