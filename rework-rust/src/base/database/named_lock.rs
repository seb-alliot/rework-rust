//! What only one transaction at a time may do, although there is no row to hold for it.
use runique::{prelude::*, sea_orm::DatabaseTransaction};
use sea_query::{Func, Query};

/// Waits for the lock `name`, then holds it until the end of the transaction. The
/// TypeScript bot names its own the same way: neither goes past the other.
pub async fn hold(transaction: &DatabaseTransaction, name: String) -> Result<(), DbErr> {
    let name = Func::cust("hashtext").arg(name);
    let lock = Func::cust("pg_advisory_xact_lock").arg(name);
    transaction
        .execute(&Query::select().expr(lock).to_owned())
        .await?;
    Ok(())
}
