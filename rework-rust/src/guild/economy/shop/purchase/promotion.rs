//! The promo code of a purchase.
use runique::prelude::*;
use runique::sea_orm::DatabaseTransaction;
use sea_query::ExprTrait;

use super::refused;
use crate::formulaires::PromoCode;
use base_database::db::now;
use entities_games::{
    shop_offer::Model as Offer,
    shop_order::{self as order, ShopOrderStatus},
    shop_promo_code::{Column, Entity, Model},
};
use guild_progression::refusals::Stopped;

const UNKNOWN: &str = "site_shop_err_code";
const OVER: &str = "site_shop_err_code_expired";
const USED: &str = "site_shop_err_code_used";

pub struct Promotion(Model);

impl Promotion {
    /// The code as typed, once it is known to lower the price of the offer for this member;
    /// `None` when they typed none.
    pub async fn typed(
        db: &ADb,
        offer: &Offer,
        buyer_id: &str,
        typed: &str,
    ) -> Result<Option<Self>, Stopped> {
        if typed.is_empty() {
            return Ok(None);
        }
        let code = PromoCode::written(typed).ok_or_else(|| refused(UNKNOWN))?;
        let guild_id = offer.guild_id.as_str();
        let promo = search!(Entity => GuildId eq guild_id, Code eq code, Enabled eq true)
            .first(db)
            .await?
            .ok_or_else(|| refused(UNKNOWN))?;
        let is_over = promo.expires_at.is_some_and(|end| end <= now())
            || promo.max_uses.is_some_and(|most| promo.uses >= most);
        if is_over {
            return Err(refused(OVER));
        }
        let offers = promo.offer_ids.as_deref().unwrap_or_default();
        if !offers.is_empty() && !offers.contains(&offer.id) {
            return Err(refused("site_shop_err_code_offer"));
        }
        let promotion = Self(promo);
        promotion.check_unused(db, buyer_id).await?;
        Ok(Some(promotion))
    }

    pub fn id(&self) -> &str {
        &self.0.id
    }

    /// `price` once lowered: a percentage wins over an amount.
    pub fn lowered(&self, price: i32) -> i32 {
        if let Some(percent) = self.0.percent_off.filter(|percent| *percent != 0) {
            let kept = i64::from(100 - percent.clamp(0, 100));
            return i32::try_from(i64::from(price) * kept / 100).unwrap_or(price);
        }
        let taken_off = self.0.amount_off.unwrap_or(0);
        Ord::max(0, price.saturating_sub(taken_off))
    }

    /// Counts one more use, held until the purchase ends: the same member who buys twice at
    /// once uses it once.
    pub async fn take_use(
        &self,
        transaction: &DatabaseTransaction,
        buyer_id: &str,
    ) -> Result<(), Stopped> {
        let mut using = Entity::update_many()
            .col_expr(Column::Uses, Expr::col(Column::Uses).add(1))
            .filter(Column::Id.eq(self.id()))
            .filter(Column::Enabled.eq(true));
        if let Some(most) = self.0.max_uses {
            using = using.filter(Column::Uses.lt(most));
        }
        if using.exec(transaction).await?.rows_affected == 0 {
            return Err(refused(OVER));
        }
        self.check_unused(transaction, buyer_id).await
    }

    async fn check_unused<C: ConnectionTrait>(
        &self,
        db: &C,
        buyer_id: &str,
    ) -> Result<(), Stopped> {
        let used = search!(order::Entity =>
            GuildId eq self.0.guild_id.as_str(), BuyerId eq buyer_id,
            PromoCodeId eq self.id(), Status ne ShopOrderStatus::Refused)
        .into_select()
        .count(db)
        .await?;
        if used > 0 {
            return Err(refused(USED));
        }
        Ok(())
    }
}
