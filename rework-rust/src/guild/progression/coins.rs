//! The coins of a member: the balance of the character they play.
use runique::prelude::*;
use runique::sea_orm::TransactionTrait;
use sea_query::{Alias, ExprTrait, OnConflict};

use crate::as_column;
use base_database::{data_server::data_server_of, db::now};
use entities_games::rpg_profile::{ActiveModel, Column, Entity};

/// The members one statement writes: a statement only takes so many values.
const MEMBERS_AT_ONCE: usize = 1000;

/// The server whose coins `guild_id` uses: the `data_id` of what follows.
pub async fn server_of(db: &ADb, guild_id: &str) -> String {
    data_server_of(db, guild_id, Entity).await
}

/// Adds `amount` coins to the member, whose character is created when they have
/// none. `data_id` is the server whose data is used.
///
/// Called in the transaction of what earns them, it is undone with it.
pub async fn give<C: ConnectionTrait>(
    db: &C,
    data_id: &str,
    user_id: &str,
    amount: i64,
) -> Result<(), DbErr> {
    let amount = as_column(amount);
    if amount <= 0 {
        return Ok(());
    }
    let row = ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(data_id.to_string()),
        user_id: Set(user_id.to_string()),
        balance: Set(amount),
        last_energy_tick: Set(Some(now())),
        updated_at: Set(now()),
        ..Default::default()
    };
    let held = Expr::col((Entity, Column::Balance));
    Entity::insert(row)
        .on_conflict(
            OnConflict::columns([Column::GuildId, Column::UserId])
                .value(Column::Balance, held.add(amount))
                .update_column(Column::UpdatedAt)
                .to_owned(),
        )
        .exec_without_returning(db)
        .await?;
    Ok(())
}

/// Gives each member their coins, all or none of them. A member named twice gets both
/// amounts.
pub async fn give_several(db: &ADb, data_id: &str, gifts: &[(&str, i64)]) -> Result<(), DbErr> {
    let transaction = db.begin().await?;
    give_several_in(&transaction, data_id, gifts).await?;
    transaction.commit().await
}

/// [`give_several`], in the transaction of what gives them.
pub async fn give_several_in<C: ConnectionTrait>(
    db: &C,
    data_id: &str,
    gifts: &[(&str, i64)],
) -> Result<(), DbErr> {
    let mut amounts: HashMap<&str, i64> = HashMap::new();
    for (user_id, amount) in gifts.iter().filter(|(_, amount)| *amount > 0) {
        *amounts.entry(*user_id).or_default() += amount;
    }
    let mut amounts: Vec<(&str, i64)> = amounts.into_iter().collect();
    // Always in the same order: two such writes would otherwise wait for each other.
    amounts.sort_unstable();
    for batch in amounts.chunks(MEMBERS_AT_ONCE) {
        let rows = batch.iter().map(|(user_id, amount)| ActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            guild_id: Set(data_id.to_string()),
            user_id: Set((*user_id).to_string()),
            balance: Set(as_column(*amount)),
            last_energy_tick: Set(Some(now())),
            updated_at: Set(now()),
            ..Default::default()
        });
        let given = Expr::col((Alias::new("excluded"), Column::Balance));
        Entity::insert_many(rows)
            .on_conflict(
                OnConflict::columns([Column::GuildId, Column::UserId])
                    .value(
                        Column::Balance,
                        Expr::col((Entity, Column::Balance)).add(given),
                    )
                    .update_column(Column::UpdatedAt)
                    .to_owned(),
            )
            .exec_without_returning(db)
            .await?;
    }
    Ok(())
}

/// Takes `amount` coins the member pays; `false`, and nothing taken, when they
/// don't have them.
pub async fn pay<C: ConnectionTrait>(
    db: &C,
    data_id: &str,
    user_id: &str,
    amount: i64,
) -> Result<bool, DbErr> {
    let amount = as_column(amount);
    let paid = Entity::update_many()
        .col_expr(Column::Balance, Expr::col(Column::Balance).sub(amount))
        .col_expr(Column::UpdatedAt, Expr::value(now()))
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::UserId.eq(user_id))
        .filter(Column::Balance.gte(amount))
        .exec(db)
        .await?;
    Ok(paid.rows_affected > 0)
}

/// Takes back `amount` coins given before. Those already spent make no debt: the
/// balance stops at zero.
pub async fn take_back<C: ConnectionTrait>(
    db: &C,
    data_id: &str,
    user_id: &str,
    amount: i64,
) -> Result<(), DbErr> {
    if amount <= 0 || pay(db, data_id, user_id, amount).await? {
        return Ok(());
    }
    Entity::update_many()
        .col_expr(Column::Balance, Expr::value(0))
        .col_expr(Column::UpdatedAt, Expr::value(now()))
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::UserId.eq(user_id))
        .filter(Column::Balance.gt(0))
        .filter(Column::Balance.lt(as_column(amount)))
        .exec(db)
        .await?;
    Ok(())
}
