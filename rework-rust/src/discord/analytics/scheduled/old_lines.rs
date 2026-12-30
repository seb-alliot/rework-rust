//! What is too old to be shown is erased at night (`statsRetentionService.ts`,
//! `pruneOldWordStats`): these tables have lines by member, by channel and by day.
//!
//! Not those of the servers, the channels and the members by day: some pages add up all
//! they hold.
use runique::prelude::*;
use runique::{
    chrono::TimeDelta,
    sea_orm::{ConnectionTrait, EntityName},
};
use sea_query::{
    Alias, Func, Order, OverStatement, Query as Statement, SelectStatement, TableRef,
    WindowStatement,
};

use crate::ANALYTICS;
use discord_shared::{failures::Failed, owner};
use entities_measures::{
    channel_response_daily_stat, command_usage_daily_stat, content_item_daily_stat,
    guild_hourly_stat, guild_word_stat, member_interaction_daily_stat, message_content_daily_stat,
    module_performance_stat, module_usage_stat, reaction_role_daily_stat,
};
use entities_wrapped_recaps::{
    member_gain_daily_stat, member_hourly_stat, member_role_gain, message_reaction_daily_stat,
    staff_grade_change, voice_co_presence_daily_stat,
};

/// A year shown and the one before it, with some room.
const KEPT_DAYS: i64 = 800;
const WORDS_KEPT_DAYS: i64 = 90;
/// Erased at once: more would hold the table and swell the journal of the database.
const BATCH: u64 = 20_000;
const MOST_BATCHES: usize = 100;
/// The messages with the most reactions, kept for each day of a server.
const REACTED_KEPT: i64 = 50;
/// The days looked at again, should the bot have been stopped.
const REACTED_DAYS: i64 = 8;

/// Its name, for the journal, and how a query names it.
type Table = (&'static str, TableRef);

fn table<E: EntityName>() -> Table {
    let entity = E::default();
    (entity.table_name(), entity.table_ref())
}

pub async fn erase_statistics(engine: &AEngine) -> Result<(), Failed> {
    let db = &engine.db;
    let mut erased = match erase_little_reacted(db).await {
        Ok(erased) => erased,
        Err(error) => {
            tracing::error!(%error, "messages peu réagis non purgés");
            0
        }
    };
    let before = day_ago(KEPT_DAYS);
    let tables = [
        table::<guild_hourly_stat::Entity>(),
        table::<member_interaction_daily_stat::Entity>(),
        table::<channel_response_daily_stat::Entity>(),
        table::<content_item_daily_stat::Entity>(),
        table::<message_content_daily_stat::Entity>(),
        table::<command_usage_daily_stat::Entity>(),
        table::<reaction_role_daily_stat::Entity>(),
        table::<module_usage_stat::Entity>(),
        table::<module_performance_stat::Entity>(),
        table::<member_hourly_stat::Entity>(),
        table::<member_gain_daily_stat::Entity>(),
        table::<voice_co_presence_daily_stat::Entity>(),
        table::<message_reaction_daily_stat::Entity>(),
        table::<member_role_gain::Entity>(),
        table::<staff_grade_change::Entity>(),
    ];
    for table in tables {
        erased += erase_logged(db, table, &before).await;
    }
    if erased > 0 {
        tracing::info!(erased, "anciennes statistiques purgées");
    }
    Ok(())
}

pub async fn erase_words(engine: &AEngine) -> Result<(), Failed> {
    let words = table::<guild_word_stat::Entity>();
    let erased = erase_logged(&engine.db, words, &day_ago(WORDS_KEPT_DAYS)).await;
    if erased > 0 {
        tracing::info!(erased, "anciens mots purgés");
    }
    Ok(())
}

/// The UTC day so many days ago, as the tables write it.
fn day_ago(days: i64) -> String {
    let day = Utc::now().date_naive() - TimeDelta::days(days);
    day.to_string()
}

/// Erases the lines of the days before `before`; how many. A table that refuses leaves the
/// others their turn.
async fn erase_logged(db: &ADb, (name, table): Table, before: &str) -> u64 {
    let mut erased = 0;
    for _ in 0..MOST_BATCHES {
        if !owner::has(ANALYTICS) {
            break;
        }
        match erase_batch(db, &table, before).await {
            Ok(lines) => {
                erased += lines;
                if lines < BATCH {
                    break;
                }
            }
            Err(error) => {
                tracing::error!(%error, table = name, "anciennes lignes non purgées");
                break;
            }
        }
    }
    erased
}

async fn erase_batch(db: &ADb, table: &TableRef, before: &str) -> Result<u64, DbErr> {
    use sea_query::ExprTrait;

    let old = Statement::select()
        .column(place())
        .from(table.clone())
        .and_where(Expr::col(Alias::new("dateKey")).lt(before))
        .limit(BATCH)
        .to_owned();
    erase_chosen(db, table.clone(), old).await
}

/// Only keeps the first messages of each day that is over.
async fn erase_little_reacted(db: &ADb) -> Result<u64, DbErr> {
    use message_reaction_daily_stat::{Column, Entity};

    let rank = || Alias::new("rank");
    let ranks = WindowStatement::new()
        .partition_by_columns([Column::GuildId, Column::DateKey])
        .order_by(Column::ReactionsCount, Order::Desc)
        .take();
    let ranked = Statement::select()
        .column(place())
        .expr_window_as(Func::cust("row_number"), ranks, rank())
        .from(Entity)
        .and_where(Column::DateKey.gte(day_ago(REACTED_DAYS)))
        .and_where(Column::DateKey.lt(day_ago(1)))
        .to_owned();
    let last = {
        use sea_query::ExprTrait;
        Expr::col(rank()).gt(REACTED_KEPT)
    };
    let last = Statement::select()
        .column(place())
        .from_subquery(ranked, Alias::new("ranked"))
        .and_where(last)
        .to_owned();
    erase_chosen(db, Entity.table_ref(), last).await
}

/// Where PostgreSQL keeps a line: what tells it from the others in any table.
fn place() -> Alias {
    Alias::new("ctid")
}

async fn erase_chosen(db: &ADb, table: TableRef, chosen: SelectStatement) -> Result<u64, DbErr> {
    use sea_query::ExprTrait;

    let erase = Statement::delete()
        .from_table(table)
        .and_where(Expr::col(place()).in_subquery(chosen))
        .to_owned();
    Ok(db.execute(&erase).await?.rows_affected())
}
