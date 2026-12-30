//! Paying a place taken on a drop, once: from the click, or later from the cycle.
use runique::prelude::*;
use runique::sea_orm::{ConnectionTrait, TransactionTrait};

use super::{feed_group, items};
use base_bot::told::business_events::{BusinessEvent, announce};
use base_database::db::now;
use base_discord::server_content::server;
use base_web::response::Failure;
use entities_games::{
    drop,
    drop_claim::{ActiveModel, Column, Entity},
};
use guild_progression::{
    belongings, characters,
    clans::{
        contributions::source,
        member_points::{self, Award},
        points_feed::Group,
    },
    coins,
    levels::xp::{self, Given},
};

/// The place to pay, and whose it is.
#[derive(Clone, Copy)]
pub(super) struct Claim<'a> {
    pub id: &'a str,
    pub user_id: &'a str,
}

pub(super) enum Paid {
    Now,
    /// Somebody else paid it meanwhile.
    Before,
    /// There is nothing the member can get: their place goes back.
    Nothing,
}

/// Pays the place and tells the automations. After an error, it stays to be paid.
///
/// What only lives in the database is paid in the transaction that says so. XP and clan
/// points go through Discord too: they are marked once paid, and a bot stopped in between
/// would pay them twice. This rare case is better than a click that brings nothing.
pub(super) async fn pay(
    engine: &AEngine,
    guild_id: &str,
    drop: &drop::Model,
    claim: Claim<'_>,
) -> Result<Paid, Failure> {
    let paid = match drop.kind.as_str() {
        "XP" => pay_xp(engine, guild_id, drop, claim).await?,
        "CLAN_POINTS" => pay_clan_points(engine, guild_id, drop, claim).await?,
        "RPG_XP" | "COINS" | "RPG_ITEM" => pay_in_game(&engine.db, guild_id, drop, claim).await?,
        _ => Paid::Nothing,
    };
    if matches!(paid, Paid::Now) {
        let event = BusinessEvent::DropClaimed {
            channel_id: drop.channel_id.clone(),
            user_id: claim.user_id.to_string(),
            drop_type: drop.kind.clone(),
            amount: drop.amount.into(),
        };
        announce(guild_id, &event);
    }
    Ok(paid)
}

/// Says the place is paid; `false` when it already was.
async fn mark<C: ConnectionTrait>(db: &C, claim: Claim<'_>) -> Result<bool, DbErr> {
    let marked = Entity::update_many()
        .set(ActiveModel {
            paid_at: Set(Some(now())),
            ..Default::default()
        })
        .filter(Column::Id.eq(claim.id))
        .filter(Column::PaidAt.is_null())
        .exec(db)
        .await?;
    Ok(marked.rows_affected > 0)
}

async fn mark_after(db: &ADb, claim: Claim<'_>) -> Result<Paid, DbErr> {
    let is_first = mark(db, claim).await?;
    Ok(if is_first { Paid::Now } else { Paid::Before })
}

async fn pay_xp(
    engine: &AEngine,
    guild_id: &str,
    drop: &drop::Model,
    claim: Claim<'_>,
) -> Result<Paid, Failure> {
    let given = Given {
        channel_id: Some(&drop.channel_id),
        ..Given::default()
    };
    let reached = xp::give(engine, guild_id, claim.user_id, drop.amount.into(), given).await?;
    if reached.is_none() {
        // The levels were just turned off: the gain waits for them.
        let why = "les niveaux viennent d'être éteints".to_string();
        return Err(DbErr::Custom(why).into());
    }
    Ok(mark_after(&engine.db, claim).await?)
}

async fn pay_clan_points(
    engine: &AEngine,
    guild_id: &str,
    drop: &drop::Model,
    claim: Claim<'_>,
) -> Result<Paid, Failure> {
    // Read first: with Discord out of reach, the member would pass for someone without a
    // clan, and lose their place.
    server::member(guild_id, claim.user_id).await?;
    let award = Award {
        user_id: claim.user_id.to_string(),
        amount: drop.amount.into(),
    };
    // All the winners are told in one message, once the drop is over.
    let group = Group {
        key: feed_group(&drop.id),
        ends_at: drop.expires_at,
    };
    let granted =
        member_points::award(engine, guild_id, source::DROP, &[award], Some(&group)).await?;
    if granted.get(claim.user_id).is_none_or(|points| *points <= 0) {
        return Ok(Paid::Nothing);
    }
    Ok(mark_after(&engine.db, claim).await?)
}

async fn pay_in_game(
    db: &ADb,
    guild_id: &str,
    drop: &drop::Model,
    claim: Claim<'_>,
) -> Result<Paid, Failure> {
    // Not the server of the drop: this one may keep its economy for itself.
    let data_id = coins::server_of(db, guild_id).await;
    let (data_id, user_id) = (data_id.as_str(), claim.user_id);
    let item_id = drop.item_id.as_deref().unwrap_or_default();
    if drop.kind == "RPG_ITEM" {
        // It may be gone since. The list of the server isn't read again: it says what may
        // fall, and this one already did.
        let still = items::worth_giving(db, guild_id, data_id, &[item_id]).await?;
        if still.is_empty() {
            return Ok(Paid::Nothing);
        }
    }

    let transaction = db.begin().await?;
    if !mark(&transaction, claim).await? {
        return Ok(Paid::Before);
    }
    match drop.kind.as_str() {
        "RPG_XP" => {
            characters::earn(&transaction, data_id, user_id, 0, drop.amount.into()).await?;
        }
        "COINS" => coins::give(&transaction, data_id, user_id, drop.amount.into()).await?,
        _ => {
            belongings::add_item(&transaction, data_id, user_id, item_id, drop.amount).await?;
        }
    }
    transaction.commit().await?;
    Ok(Paid::Now)
}
