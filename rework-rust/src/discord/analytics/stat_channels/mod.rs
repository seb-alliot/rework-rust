//! The channels whose name shows a figure of the server (`events/stats.ts`): written again
//! once arrivals and departures calm down, and every ten minutes for what no event tells,
//! like the hour or who is online.
mod calm;
mod facts;
mod figures;
mod naming;
mod renaming;

use runique::{
    prelude::{serde_json::Value, *},
    tokio::task::JoinSet,
};

use crate::ANALYTICS;
use base_bot::presence;
use discord_shared::{
    failures::Failed,
    module::{Heard, Request},
    owner, servers,
};
use entities_servers::guild::{Column, Entity};

/// A server waits for Discord at each of its channels: the others go on meanwhile.
const MOST_SERVERS_AT_ONCE: usize = 5;

pub async fn on_member_moved(heard: &Heard) -> Result<(), Failed> {
    if let Some(guild_id) = &heard.guild_id {
        calm::wait_for(&heard.engine, guild_id);
    }
    Ok(())
}

/// Nobody waits for the answer.
pub async fn on_request(request: &Request) -> Result<Value, Failed> {
    rename_if_ours(&request.engine, &request.guild_id).await?;
    Ok(Value::Null)
}

pub async fn rename_everywhere(engine: &AEngine) -> Result<(), Failed> {
    let guild_ids = search!(Entity => StatsEnabled eq true)
        .into_select()
        .select_only()
        .column(Column::Id)
        .into_tuple::<String>()
        .all(&engine.db)
        .await?;
    let mut under_way = JoinSet::new();
    for guild_id in guild_ids {
        if under_way.len() >= MOST_SERVERS_AT_ONCE {
            note_ended(under_way.join_next().await);
        }
        let engine = engine.clone();
        under_way.spawn(async move { rename_in(&engine, &guild_id).await });
    }
    while !under_way.is_empty() {
        note_ended(under_way.join_next().await);
    }
    Ok(())
}

fn note_ended(ended: Option<Result<(), tokio::task::JoinError>>) {
    if let Some(Err(error)) = ended {
        tracing::error!(%error, "salons compteurs d'un serveur interrompus");
    }
}

/// Writes the figures of the server again. Nobody asked: a failure is only logged.
async fn rename_in(engine: &AEngine, guild_id: &str) {
    if let Err(failure) = rename_if_ours(engine, guild_id).await {
        tracing::error!(%failure, guild_id, "salons compteurs non mis à jour");
    }
}

/// Asked for each server and not at the event: the bot that answers and the module may
/// have changed since.
async fn rename_if_ours(engine: &AEngine, guild_id: &str) -> Result<(), Failed> {
    let is_ours =
        !presence::is_blocked() && owner::has(ANALYTICS) && servers::is_served_here(guild_id);
    if !is_ours || !servers::ran_lately(engine, guild_id, ANALYTICS).await? {
        return Ok(());
    }
    naming::rename_all(engine, guild_id).await
}
