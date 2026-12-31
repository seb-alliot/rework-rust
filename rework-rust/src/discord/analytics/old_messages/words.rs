//! The words of the messages kept before the server asked for them to be counted.
use runique::{
    prelude::{serde_json::Value, *},
    sea_orm::Condition,
};
use sea_query::extension::postgres::PgExpr;

use super::{
    fill_mentions,
    status::{Purpose, Reading, State, Status},
};
use crate::{
    consent,
    waiting::{Moment, Waiting},
    words::tokens::words_of,
};
use base_bot::presence;
use base_database::db::now;
use base_writing::{format::iso_date, sent_values::date_in};
use discord_shared::{checks::failures::Failed, server::servers};
use entities_measures::message_log;
use entities_servers::guild;

const PART: u64 = 2000;
/// How many messages are read between two writes.
const WRITTEN_EVERY: u64 = 20_000;
const NOTHING_KEPT: &str =
    "La journalisation des messages est désactivée : aucun historique à indexer.";

/// Whether the server lets its words be counted, then its status.
type Row = (bool, bool, bool, Option<Value>);

fn settings() -> Select<guild::Entity> {
    guild::Entity::find().select_only().columns([
        guild::Column::AnalyticsEnabled,
        guild::Column::WordStatsEnabled,
        guild::Column::MessageLoggingEnabled,
        guild::Column::WordStatsBackfillStatus,
    ])
}

/// Says which messages are to be read, those before now, and whether there are any left.
/// One that was stopped goes on where it was.
pub(super) async fn prepare(engine: &AEngine, guild_id: &str) -> Result<bool, Failed> {
    let row: Option<Row> = settings()
        .filter(guild::Column::Id.eq(guild_id))
        .into_tuple()
        .one(&engine.db)
        .await?;
    let Some((is_counted, has_words, has_messages, kept)) = row else {
        return Ok(false);
    };
    let before = Status::read(kept).unwrap_or_default();
    let is_done = matches!(before.state, State::InProgress | State::Completed);
    if !is_counted || !has_words || is_done {
        return Ok(false);
    }
    let written_now = iso_date(&now());
    // From now on, those that come are counted.
    consent::forget(guild_id);
    // Tried before, the messages since it began were counted as they came.
    let began = before.started_at.as_ref().or(before.completed_at.as_ref());
    let cutoff = before.cutoff.as_ref().or(began).cloned();
    let next = Status {
        cutoff: Some(cutoff.unwrap_or_else(|| written_now.clone())),
        completed_at: None,
        error: None,
        ..before.clone()
    };
    let next = if has_messages {
        Status {
            state: State::InProgress,
            processed_messages: next.processed_messages.or(Some(0)),
            started_at: next.started_at.or(Some(written_now)),
            ..next
        }
    } else {
        Status {
            error: Some(NOTHING_KEPT.to_string()),
            ..next.ended(State::Skipped)
        }
    };
    let mut reading = Reading {
        db: &engine.db,
        guild_id,
        purpose: Purpose::Words,
        status: before,
    };
    let is_prepared = reading.move_to(next, Waiting::default()).await?;
    Ok(is_prepared && has_messages)
}

/// Goes on with what a stop of the bot cut. The TypeScript bot doesn't say which messages
/// it was reading: its own are left as they are.
pub(super) async fn go_on_everywhere(engine: &AEngine) -> Result<(), DbErr> {
    let status = || Expr::col(guild::Column::WordStatsBackfillStatus);
    let is_cut = {
        use sea_query::ExprTrait;

        Condition::all()
            .add(status().cast_json_field("status").eq("IN_PROGRESS"))
            .add(status().cast_json_field("cutoff").is_not_null())
    };
    let guild_ids = search!(
        guild::Entity =>
        AnalyticsEnabled eq true,
        WordStatsEnabled eq true
    )
    .into_select()
    .select_only()
    .column(guild::Column::Id)
    .filter(is_cut)
    .into_tuple::<String>()
    .all(&engine.db)
    .await?;
    for guild_id in guild_ids {
        if presence::is_blocked() {
            return Ok(());
        }
        if !servers::is_served_here(&guild_id) {
            continue;
        }
        if let Err(error) = go_on(engine, &guild_id).await {
            tracing::error!(%error, guild_id, "indexation des mots impossible");
        }
    }
    Ok(())
}

/// Reads the messages of the server from where it was; their mentions first.
pub(super) async fn go_on(engine: &AEngine, guild_id: &str) -> Result<(), DbErr> {
    let row: Option<Row> = settings()
        .filter(guild::Column::Id.eq(guild_id))
        .into_tuple()
        .one(&engine.db)
        .await?;
    let status = row.and_then(|(.., kept)| Status::read(kept));
    let Some(status) = status.filter(|status| status.state == State::InProgress) else {
        return Ok(());
    };
    let Some(cutoff) = status.cutoff.as_deref().and_then(date_in) else {
        return Ok(());
    };
    let is_started = status.cursor.is_some();
    let mut reading = Reading {
        db: &engine.db,
        guild_id,
        purpose: Purpose::Words,
        status,
    };
    if !is_started {
        fill_mentions(engine, guild_id).await;
    }
    if let Err(error) = index(&mut reading, cutoff).await {
        reading.fail(&error.into()).await;
    }
    Ok(())
}

/// The messages of members, with a text, from before `cutoff`.
fn messages(guild_id: &str, cutoff: NaiveDateTime) -> Select<message_log::Entity> {
    search!(
        message_log::Entity =>
        GuildId eq guild_id,
        IsBot eq false,
        CreatedAt lt cutoff,
        Content ne ""
    )
    .into_select()
}

async fn index(reading: &mut Reading<'_>, cutoff: NaiveDateTime) -> Result<(), DbErr> {
    use message_log::Column;

    let (db, guild_id) = (reading.db, reading.guild_id);
    let Ok(guild) = guild_id.parse::<u64>() else {
        return Ok(());
    };
    let mut next = reading.status.clone();
    if next.total_messages.is_none() {
        let total = messages(guild_id, cutoff).count(db).await?;
        next.total_messages = i64::try_from(total).ok();
    }
    let total = next.total_messages;
    tracing::info!(total, guild_id, "indexation des mots des anciens messages");

    let mut counted = Waiting::default();
    let mut since_written = 0;
    loop {
        if presence::is_blocked() {
            return Ok(());
        }
        let mut part = messages(guild_id, cutoff);
        if let Some(cursor) = &next.cursor {
            part = part.filter(Column::Id.gt(cursor));
        }
        let part: Vec<(String, String, NaiveDateTime)> = part
            .select_only()
            .columns([Column::Id, Column::Content, Column::CreatedAt])
            .order_by_asc(Column::Id)
            .limit(PART)
            .into_tuple()
            .all(db)
            .await?;
        for (_, content, created_at) in &part {
            for word in words_of(content) {
                counted.add_word(guild, word, Moment::at(*created_at));
            }
        }
        let read = part.len() as u64;
        since_written += read;
        if let Some((last, ..)) = part.last() {
            next.cursor = Some(last.clone());
            let processed = next.processed_messages.unwrap_or(0);
            next.processed_messages = Some(processed + read as i64);
        }
        let is_last = read < PART;
        if !is_last && since_written < WRITTEN_EVERY {
            continue;
        }
        let words = next.indexed_words.unwrap_or(0) + counted.word_lines() as i64;
        next.indexed_words = Some(words);
        if is_last {
            next = next.ended(State::Completed);
        }
        let counted = std::mem::take(&mut counted);
        if !reading.move_to(next.clone(), counted).await? {
            return Ok(());
        }
        since_written = 0;
        if is_last {
            tracing::info!(guild_id, words, "mots des anciens messages indexés");
            return Ok(());
        }
    }
}
