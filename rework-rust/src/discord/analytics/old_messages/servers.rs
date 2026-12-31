//! The servers whose old messages are still to be read, for their content or for their
//! conversations: a migration noted them, with the moment the messages began to be counted
//! as they come.
use runique::prelude::{serde_json::Value, *};
use sea_query::extension::postgres::PgExpr;

use super::{
    content, conversations,
    status::{Purpose, Reading, State, Status},
};
use crate::waiting::Waiting;
use base_bot::presence;
use base_database::db::now;
use base_writing::{format::iso_date, sent_values::date_in};
use discord_shared::{checks::failures::Failed, server::servers};
use entities_measures::message_log;
use entities_servers::guild::{Column, Entity};

/// One after the other.
pub(super) async fn read_everywhere(engine: &AEngine, purpose: Purpose) -> Result<(), DbErr> {
    let is_left = {
        use sea_query::ExprTrait;

        Expr::col(purpose.column())
            .cast_json_field("status")
            .is_in(["PENDING", "IN_PROGRESS"])
    };
    let left: Vec<(String, bool, bool, Option<Value>)> = Entity::find()
        .select_only()
        .columns([
            Column::Id,
            Column::AnalyticsEnabled,
            Column::MessageLoggingEnabled,
            purpose.column(),
        ])
        .filter(is_left)
        .into_tuple()
        .all(&engine.db)
        .await?;
    for (guild_id, is_counted, has_messages, kept) in left {
        if presence::is_blocked() {
            return Ok(());
        }
        let Some(status) = Status::read(kept) else {
            continue;
        };
        let Some(cutoff) = status.cutoff.as_deref().and_then(date_in) else {
            continue;
        };
        let mut reading = Reading {
            db: &engine.db,
            guild_id: &guild_id,
            purpose,
            status,
        };
        if !is_counted || !has_messages {
            let skipped = reading.status.clone().ended(State::Skipped);
            reading.move_to(skipped, Waiting::default()).await?;
            continue;
        }
        // The bot isn't there, or not any more: another time.
        if !servers::is_still_served(&guild_id).await {
            continue;
        }
        if let Err(error) = read_server(engine, &mut reading, cutoff).await {
            reading.fail(&Failed::from(error)).await;
        }
    }
    Ok(())
}

async fn read_server(
    engine: &AEngine,
    reading: &mut Reading<'_>,
    cutoff: NaiveDateTime,
) -> Result<(), DbErr> {
    let guild_id = reading.guild_id;
    let mut next = reading.status.clone();
    if next.total_messages.is_none() {
        let total = messages(guild_id, cutoff).count(reading.db).await?;
        next.total_messages = i64::try_from(total).ok();
    }
    next.state = State::InProgress;
    next.started_at = next.started_at.or_else(|| Some(iso_date(&now())));
    if !reading.move_to(next.clone(), Waiting::default()).await? {
        return Ok(());
    }
    let (total, purpose) = (next.total_messages, reading.purpose);
    tracing::info!(total, guild_id, ?purpose, "lecture des anciens messages");
    match purpose {
        Purpose::Conversations => conversations::read(engine, reading, cutoff, next).await,
        // The words have a reading of their own.
        Purpose::Content | Purpose::Words => content::read(reading, cutoff, next).await,
    }
}

/// The messages of members from before `cutoff`.
pub(super) fn messages(guild_id: &str, cutoff: NaiveDateTime) -> Select<message_log::Entity> {
    search!(
        message_log::Entity =>
        GuildId eq guild_id,
        IsBot eq false,
        CreatedAt lt cutoff
    )
    .into_select()
}
