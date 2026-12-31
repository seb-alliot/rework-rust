//! The lock under which the confessions and the replies of a server are written: two sent
//! at once go one after the other, and the second sees the first.
use runique::{
    prelude::*,
    sea_orm::{DatabaseTransaction, TransactionTrait},
};
use sea_query::{Func, Query};

/// Opens a transaction that holds the lock until its end.
///
/// The first lock is the one of the TypeScript bot, named by the server that asks. The
/// servers of a network share their numbers: they also hold the one of the main server
/// `data_id`. Who waits for the second holds nothing the main server waits for.
pub(super) async fn begin(
    db: &ADb,
    guild_id: &str,
    data_id: &str,
) -> Result<DatabaseTransaction, DbErr> {
    let transaction = db.begin().await?;
    hold(&transaction, guild_id).await?;
    if data_id != guild_id {
        hold(&transaction, data_id).await?;
    }
    Ok(transaction)
}

async fn hold(transaction: &DatabaseTransaction, guild_id: &str) -> Result<(), DbErr> {
    let name = Func::cust("hashtext").arg(format!("confession:{guild_id}"));
    let lock = Func::cust("pg_advisory_xact_lock").arg(name);
    transaction
        .execute(&Query::select().expr(lock).to_owned())
        .await?;
    Ok(())
}
