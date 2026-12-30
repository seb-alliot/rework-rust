//! Writing what was counted, by parts. What the database can't take now waits for the next
//! time, and nothing is lost of it.
use std::mem;

use runique::{
    prelude::*,
    sea_orm::{DatabaseTransaction, EntityName, SqlErr},
    tokio::sync::{Mutex, MutexGuard},
};

use super::{
    Waiting, signals,
    tables::{
        Counts,
        channels::{ChannelDay, MessageDay},
        content::ContentDay,
        conversations::{ExchangeDay, ResponseDay},
        items::ItemDay,
        mass_pings::MassPing,
        members::{GainDay, MemberDay, MemberHour, PairDay, RoleDay},
        servers::{ServerDay, ServerHour},
        words::WordDay,
    },
    waiting,
};

/// The most lines in one query.
const LINES: usize = 500;
/// The most lines a table keeps while the database is away.
pub(super) const MOST_KEPT: usize = 200_000;

/// One writer at a time: two could wait for each other's lines.
static TURN: Mutex<()> = Mutex::const_new(());

/// One table after the other, and never twice at once: a slow database isn't asked for
/// more.
pub(super) async fn write(db: &ADb) {
    let _turn = TURN.lock().await;
    write_table::<ServerDay>(db).await;
    write_table::<ServerHour>(db).await;
    write_table::<ChannelDay>(db).await;
    write_table::<MemberDay>(db).await;
    write_table::<MemberHour>(db).await;
    write_table::<GainDay>(db).await;
    write_table::<PairDay>(db).await;
    write_table::<MessageDay>(db).await;
    write_table::<RoleDay>(db).await;
    write_table::<WordDay>(db).await;
    write_table::<ContentDay>(db).await;
    write_table::<ItemDay>(db).await;
    write_table::<ResponseDay>(db).await;
    write_table::<ExchangeDay>(db).await;
    write_table::<MassPing>(db).await;
    signals::write(db).await;
}

/// To hold while [`write_apart`] writes, until its transaction ends.
pub async fn turn() -> MutexGuard<'static, ()> {
    TURN.lock().await
}

/// Writes what was counted of old messages, in the transaction that also says how far they
/// were read.
pub async fn write_apart(
    transaction: &DatabaseTransaction,
    mut counted: Waiting,
) -> Result<(), DbErr> {
    write_lines::<WordDay>(transaction, &mut counted).await?;
    write_lines::<ContentDay>(transaction, &mut counted).await?;
    write_lines::<ItemDay>(transaction, &mut counted).await?;
    write_lines::<ResponseDay>(transaction, &mut counted).await?;
    write_lines::<ExchangeDay>(transaction, &mut counted).await
}

async fn write_lines<T: Counts>(
    transaction: &DatabaseTransaction,
    counted: &mut Waiting,
) -> Result<(), DbErr> {
    let mut lines = mem::take(T::lines(counted)).into_iter().peekable();
    while lines.peek().is_some() {
        let part = lines.by_ref().take(LINES);
        let rows = part.map(|(key, counts)| counts.row(&key)).collect();
        insert::<T>(transaction, rows).await?;
    }
    Ok(())
}

async fn write_table<T: Counts>(db: &ADb) {
    let lines = mem::take(T::lines(&mut waiting()));
    // Added then taken back within the minute.
    let mut lines = lines
        .into_iter()
        .filter(|(_, counts)| *counts != T::default());
    loop {
        let part: Vec<(T::Key, T)> = lines.by_ref().take(LINES).collect();
        if part.is_empty() {
            return;
        }
        let rows = part.iter().map(|(key, counts)| counts.row(key)).collect();
        let Err(error) = insert::<T>(db, rows).await else {
            continue;
        };
        if is_of_a_server_gone(&error) {
            write_one_by_one(db, part).await;
            continue;
        }
        let table = table_of::<T>();
        tracing::error!(%error, table, "mesures non enregistrées, gardées pour la prochaine fois");
        put_back::<T>(part.into_iter().chain(lines));
        return;
    }
}

/// Erased meanwhile, a server has all the lines written with its own refused.
async fn write_one_by_one<T: Counts>(db: &ADb, lines: Vec<(T::Key, T)>) {
    let mut dropped = 0_usize;
    let mut lines = lines.into_iter();
    while let Some((key, counts)) = lines.next() {
        let row = counts.row(&key);
        let Err(error) = insert::<T>(db, vec![row]).await else {
            continue;
        };
        if is_of_a_server_gone(&error) {
            dropped += 1;
        } else {
            // The database went away: the others would wait for it one after the other.
            put_back::<T>(std::iter::once((key, counts)).chain(lines));
            break;
        }
    }
    if dropped > 0 {
        let table = table_of::<T>();
        tracing::warn!(dropped, table, "mesures d'un serveur effacé abandonnées");
    }
}

async fn insert<T: Counts>(db: &impl ConnectionTrait, rows: Vec<T::Row>) -> Result<(), DbErr> {
    <T::Row as ActiveModelTrait>::Entity::insert_many(rows)
        .on_conflict(T::on_conflict())
        .exec_without_returning(db)
        .await?;
    Ok(())
}

fn is_of_a_server_gone(error: &DbErr) -> bool {
    matches!(
        error.sql_err(),
        Some(SqlErr::ForeignKeyConstraintViolation(_))
    )
}

/// Adds the lines to what was counted since.
fn put_back<T: Counts>(lines: impl Iterator<Item = (T::Key, T)>) {
    let mut lost = 0_usize;
    {
        let mut waiting = waiting();
        let there = T::lines(&mut waiting);
        for (key, counts) in lines {
            if there.len() < MOST_KEPT || there.contains_key(&key) {
                *there.entry(key).or_default() += counts;
            } else {
                lost += 1;
            }
        }
    }
    if lost > 0 {
        let table = table_of::<T>();
        tracing::error!(
            lost,
            table,
            "trop de mesures en attente, les autres sont perdues"
        );
    }
}

fn table_of<T: Counts>() -> String {
    let entity = <T::Row as ActiveModelTrait>::Entity::default();
    EntityName::table_name(&entity).to_string()
}
