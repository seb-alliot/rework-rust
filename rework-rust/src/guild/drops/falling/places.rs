//! The places of a drop: taken before anything is paid, and given back when nothing is.
use runique::prelude::*;
use runique::sea_orm::{SqlErr, TransactionTrait};
use sea_query::ExprTrait;

use base_database::db::now;
use entities_games::{
    drop::{Column, Entity, Model},
    drop_claim,
};

pub(super) enum Place {
    Taken {
        claim_id: String,
        /// It was the last one.
        is_last: bool,
    },
    AlreadyTaken,
    NoneLeft,
}

/// Takes a place for the member. One line by member and by drop, and a count that only
/// grows while there is room: two clicks at once never get more than there is.
pub(super) async fn take(db: &ADb, drop: &Model, user_id: &str) -> Result<Place, DbErr> {
    let transaction = db.begin().await?;
    let claim = drop_claim::ActiveModel {
        drop_id: Set(drop.id.clone()),
        guild_id: Set(drop.guild_id.clone()),
        user_id: Set(user_id.to_string()),
        amount: Set(drop.amount),
        ..Default::default()
    };
    let claim = match claim.insert(&transaction).await {
        Ok(claim) => claim,
        Err(error) => {
            return match error.sql_err() {
                Some(SqlErr::UniqueConstraintViolation(_)) => Ok(Place::AlreadyTaken),
                _ => Err(error),
            };
        }
    };
    let mut taking = Entity::update_many()
        .col_expr(Column::ClaimCount, Expr::col(Column::ClaimCount).add(1))
        .filter(Column::Id.eq(drop.id.as_str()))
        .filter(Column::ClosedAt.is_null())
        .filter(Column::ExpiresAt.gt(now()));
    if drop.max_claims > 0 {
        taking = taking.filter(Column::ClaimCount.lt(drop.max_claims));
    }
    let taken = taking.exec_with_returning(&transaction).await?;
    // The line goes with the transaction.
    let Some(drop) = taken.into_iter().next() else {
        return Ok(Place::NoneLeft);
    };
    transaction.commit().await?;
    Ok(Place::Taken {
        claim_id: claim.id,
        is_last: drop.max_claims > 0 && drop.claim_count >= drop.max_claims,
    })
}

/// Gives the place back, unless it was paid meanwhile. One that can't be stays unpaid: the
/// cycle takes it up again.
pub(super) async fn give_back(db: &ADb, drop_id: &str, claim_id: &str) {
    if let Err(error) = try_to_give_back(db, drop_id, claim_id).await {
        tracing::error!(%error, drop_id, claim_id, "place d'un drop non rendue");
    }
}

async fn try_to_give_back(db: &ADb, drop_id: &str, claim_id: &str) -> Result<(), DbErr> {
    let transaction = db.begin().await?;
    let removed = drop_claim::Entity::delete_many()
        .filter(drop_claim::Column::Id.eq(claim_id))
        .filter(drop_claim::Column::PaidAt.is_null())
        .exec(&transaction)
        .await?;
    if removed.rows_affected > 0 {
        Entity::update_many()
            .col_expr(Column::ClaimCount, Expr::col(Column::ClaimCount).sub(1))
            .filter(Column::Id.eq(drop_id))
            .exec(&transaction)
            .await?;
    }
    transaction.commit().await
}
