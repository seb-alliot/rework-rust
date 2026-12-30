//! The places taken but not paid, after an error or a restart: the member was told their
//! gain would follow.
use runique::chrono::TimeDelta;
use runique::prelude::*;
use sea_query::ExprTrait;

use super::{
    HANDLED_AT_ONCE, READ_AT_ONCE,
    closing::write_if_over,
    is_given,
    payment::{Claim, Paid, pay},
    places, server_of,
};
use base_database::db::now;
use base_web::response::Failure;
use entities_games::{
    drop,
    drop_claim::{ActiveModel, Column, Entity, Model},
};

/// Much longer than a click takes: nobody is paying it any more.
const TRIED_AGAIN_AFTER: TimeDelta = TimeDelta::minutes(5);
const MOST_ATTEMPTS: i32 = 5;

pub(super) async fn pay_late(engine: &AEngine, is_ours: fn(&str) -> bool) -> Result<(), DbErr> {
    let before = now() - TRIED_AGAIN_AFTER;
    let unpaid = search!(
        Entity => PaidAt isnull, AbandonedAt isnull, AttemptedAt lte before, asc AttemptedAt
    )
    .limit(READ_AT_ONCE)
    .into_select()
    .find_also_related(drop::Entity)
    .all(&engine.db)
    .await?;
    let ours = unpaid
        .into_iter()
        .filter_map(|(claim, drop)| Some((claim, drop?)))
        .filter(|(claim, _)| is_ours(&claim.guild_id));
    for (claim, drop) in ours.take(HANDLED_AT_ONCE) {
        if let Err(failure) = settle(engine, is_ours, &claim, &drop).await {
            let (claim_id, drop_id) = (&claim.id, &drop.id);
            tracing::error!(
                ?failure,
                claim_id,
                drop_id,
                "versement d'un drop non repris"
            );
        }
    }
    Ok(())
}

async fn settle(
    engine: &AEngine,
    is_ours: fn(&str) -> bool,
    claim: &Model,
    drop: &drop::Model,
) -> Result<(), Failure> {
    let db = &engine.db;
    let guild_id = server_of(drop).await?;
    if !is_ours(&guild_id) || !take_turn(db, claim).await? {
        return Ok(());
    }
    // The gain was promised: it waits for its module to come back.
    if !is_given(db, &guild_id, &drop.kind).await? {
        return Ok(());
    }
    let (claim_id, user_id) = (claim.id.as_str(), claim.user_id.as_str());
    if claim.attempts >= MOST_ATTEMPTS {
        abandon(db, claim_id).await?;
        tracing::error!(
            claim_id,
            user_id,
            drop_id = drop.id,
            "versement d'un drop abandonné"
        );
        return write_if_over(db, &guild_id, &drop.id).await;
    }

    Entity::update_many()
        .col_expr(Column::Attempts, Expr::col(Column::Attempts).add(1))
        .filter(Column::Id.eq(claim_id))
        .filter(Column::PaidAt.is_null())
        .exec(db)
        .await?;
    let place = Claim {
        id: claim_id,
        user_id,
    };
    match pay(engine, &guild_id, drop, place).await? {
        Paid::Now => {
            tracing::info!(user_id, drop_id = drop.id, "versement d'un drop repris");
        }
        Paid::Before => {}
        Paid::Nothing => {
            places::give_back(db, &drop.id, claim_id).await;
            write_if_over(db, &guild_id, &drop.id).await?;
        }
    }
    Ok(())
}

/// Puts the next attempt off before this one: of two bots that read the same place, only
/// one pays it.
async fn take_turn(db: &ADb, claim: &Model) -> Result<bool, DbErr> {
    let taken = Entity::update_many()
        .set(ActiveModel {
            attempted_at: Set(now()),
            ..Default::default()
        })
        .filter(Column::Id.eq(claim.id.as_str()))
        .filter(Column::PaidAt.is_null())
        .filter(Column::AttemptedAt.eq(claim.attempted_at))
        .exec(db)
        .await?;
    Ok(taken.rows_affected > 0)
}

/// Tried too many times: the page of the drops shows it to the staff.
async fn abandon(db: &ADb, claim_id: &str) -> Result<(), DbErr> {
    Entity::update_many()
        .set(ActiveModel {
            abandoned_at: Set(Some(now())),
            ..Default::default()
        })
        .filter(Column::Id.eq(claim_id))
        .filter(Column::PaidAt.is_null())
        .exec(db)
        .await?;
    Ok(())
}
