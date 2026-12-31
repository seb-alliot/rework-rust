//! The coins members give each other (`transferCoins`).
use runique::chrono::TimeDelta;
use runique::prelude::*;
use runique::sea_orm::{Condition, TransactionTrait};
use sea_query::ExprTrait;

use crate::{
    coins,
    players::Playing,
    refusals::{Refusal, Stopped},
};
use base_database::db::now;
use entities_games::rpg_profile::{Column, Entity};

const MINUTE_MS: i64 = 60_000;

/// What both have once the coins moved.
pub struct Balances {
    pub giver: i32,
    pub receiver: i32,
}

/// What a member has, and when they last gave some.
async fn purse_of(
    db: &impl ConnectionTrait,
    data_id: &str,
    user_id: &str,
) -> Result<(i32, Option<NaiveDateTime>), DbErr> {
    let purse = search!(Entity => GuildId eq data_id, UserId eq user_id)
        .into_select()
        .select_only()
        .columns([Column::Balance, Column::LastTransferAt])
        .into_tuple()
        .one(db)
        .await?;
    Ok(purse.unwrap_or_default())
}

fn too_poor(balance: i32) -> Refusal {
    let values = [("balance", i64::from(balance))];
    Refusal::counting("eco_err_balance_insufficient", &values)
}

pub(super) async fn transfer(
    giver: &impl Playing,
    receiver_id: &str,
    amount: i32,
) -> Result<Balances, Stopped> {
    if amount <= 0 {
        return Err(Refusal::of("eco_err_amount_positive", &[]).into());
    }
    if giver.user_id() == receiver_id {
        return Err(Refusal::of("eco_err_transfer_self", &[]).into());
    }
    let (db, settings, data_id) = (giver.db(), giver.settings(), giver.data_id());
    if amount > settings.max_transfer_amount {
        let most = settings.max_transfer_amount.to_string();
        let values = [
            ("max", most.as_str()),
            ("emoji", settings.currency_emoji.as_str()),
        ];
        return Err(Refusal::of("eco_err_transfer_max", &values).into());
    }
    let (balance, last) = purse_of(db, data_id, giver.user_id()).await?;
    if balance < amount {
        return Err(too_poor(balance).into());
    }
    let at = now();
    let wait = TimeDelta::minutes(i64::from(settings.transfer_cooldown_min));
    let left = last.map(|last| (wait - (at - last)).num_milliseconds());
    if let Some(left) = left.filter(|left| *left > 0) {
        let minutes = (left + MINUTE_MS - 1) / MINUTE_MS;
        let values = [("minutes", minutes)];
        return Err(Refusal::counting("eco_err_transfer_cooldown", &values).into());
    }

    // The balance and the wait are checked again as the coins are taken: of two transfers
    // sent at once, the second is refused.
    let transaction = db.begin().await?;
    // Both are held, always in the same order: two members giving to each other at once
    // would otherwise each wait for the other.
    let both = vec![giver.user_id(), receiver_id];
    search!(Entity => GuildId eq data_id, UserId in (both), asc Id)
        .into_select()
        .select_only()
        .column(Column::Id)
        .lock_exclusive()
        .into_tuple::<String>()
        .all(&transaction)
        .await?;
    let taken = Entity::update_many()
        .col_expr(Column::Balance, Expr::col(Column::Balance).sub(amount))
        .col_expr(Column::LastTransferAt, Expr::value(at))
        .col_expr(Column::UpdatedAt, Expr::value(at))
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::UserId.eq(giver.user_id()))
        .filter(Column::Balance.gte(amount))
        .filter(
            Condition::any()
                .add(Column::LastTransferAt.is_null())
                .add(Column::LastTransferAt.lte(at - wait)),
        )
        .exec_with_returning(&transaction)
        .await?;
    let Some(taken) = taken.into_iter().next() else {
        transaction.rollback().await?;
        let (balance, _) = purse_of(db, data_id, giver.user_id()).await?;
        return Err(if balance < amount {
            too_poor(balance).into()
        } else {
            Refusal::of("eco_err_transfer_busy", &[]).into()
        });
    };
    coins::give(&transaction, data_id, receiver_id, i64::from(amount)).await?;
    let (receiver, _) = purse_of(&transaction, data_id, receiver_id).await?;
    transaction.commit().await?;
    Ok(Balances {
        giver: taken.balance,
        receiver,
    })
}
