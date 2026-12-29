//! The plans offered: those an account paid for, those a server received.
use runique::{prelude::*, utils::aliases::ADb};

use base_writing::format::IsoDate;
use entities_kotbo_admin::billing_gift as gift;
use guild_core::modules::plan::{plan_named, plan_title};

/// The most recent ones only.
const MOST_SHOWN: u64 = 25;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Gift {
    id: String,
    code: Option<String>,
    plan: &'static str,
    plan_name: &'static str,
    months: i32,
    source: String,
    amount_cents: Option<i32>,
    purchased_by_id: String,
    target_guild_id: Option<String>,
    paid_at: Option<IsoDate>,
    redeemed_by_guild_id: Option<String>,
    redeemed_at: Option<IsoDate>,
    expires_at: Option<IsoDate>,
    note: Option<String>,
    created_at: IsoDate,
}

impl From<gift::Model> for Gift {
    fn from(gift: gift::Model) -> Self {
        let plan = plan_named(&gift.plan);
        Self {
            id: gift.id,
            code: gift.code,
            plan,
            plan_name: plan_title(plan),
            months: gift.months,
            source: gift.source,
            amount_cents: gift.amount_cents,
            purchased_by_id: gift.purchased_by_id,
            target_guild_id: gift.target_guild_id,
            paid_at: gift.paid_at.map(IsoDate),
            redeemed_by_guild_id: gift.redeemed_by_guild_id,
            redeemed_at: gift.redeemed_at.map(IsoDate),
            expires_at: gift.expires_at.map(IsoDate),
            note: gift.note,
            created_at: IsoDate(gift.created_at),
        }
    }
}

pub async fn offered_by(db: &ADb, user_id: &str) -> Result<Vec<Gift>, DbErr> {
    let gifts = search!(gift::Entity => PurchasedById eq user_id, desc CreatedAt)
        .limit(MOST_SHOWN)
        .all(db)
        .await?;
    Ok(gifts.into_iter().map(Gift::from).collect())
}

pub async fn received_by(db: &ADb, guild_id: &str) -> Result<Vec<Gift>, DbErr> {
    let gifts = search!(gift::Entity => RedeemedByGuildId eq guild_id, desc RedeemedAt)
        .limit(MOST_SHOWN)
        .all(db)
        .await?;
    Ok(gifts.into_iter().map(Gift::from).collect())
}
