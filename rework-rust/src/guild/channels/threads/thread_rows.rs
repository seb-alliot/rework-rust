//! The rows of a configuration or of a panel that is saved: its naming rules, or its
//! buttons and their questions. Each is written as it is changed, but the journal and
//! the message on Discord wait for the parent to be saved, as in the old dashboard.
//!
//! Until then Redis keeps the rows as they were when the parent was last saved: it has
//! changes when the table holds others. They never expire, for nothing else would tell
//! that the message is late. The key is out of `guild:<id>:`, which writes empty.
use std::{
    collections::HashMap,
    sync::{Arc, LazyLock, Mutex, PoisonError, Weak},
};

use redis::{AsyncCommands, RedisResult};
use runique::prelude::{
    serde_json::{self, Value},
    *,
};
use tokio::sync::OwnedMutexGuard;

use super::thread_drafts::{connection, unavailable};
use base::common::web::response::Failure;

type Turn = tokio::sync::Mutex<()>;

/// The parents being written, by server and id. One is forgotten once nobody waits.
static TURNS: LazyLock<Mutex<HashMap<String, Weak<Turn>>>> = LazyLock::new(Mutex::default);

/// Waits until nobody writes the parent `id`. The bot saves it whole, rows included: a
/// row written meanwhile would be lost, and a row held in the table would stop the bot.
pub async fn wait_for_turn(guild_id: &str, id: &str) -> OwnedMutexGuard<()> {
    let turn = {
        let mut turns = TURNS.lock().unwrap_or_else(PoisonError::into_inner);
        turns.retain(|_, turn| turn.strong_count() > 0);
        let name = format!("{guild_id}:{id}");
        match turns.get(&name).and_then(Weak::upgrade) {
            Some(turn) => turn,
            None => {
                let turn = Arc::new(Turn::default());
                turns.insert(name, Arc::downgrade(&turn));
                turn
            }
        }
    };
    turn.lock_owned().await
}

fn key(guild_id: &str) -> String {
    format!("kotbo:thread-rows-saved:{guild_id}")
}

/// To call before rows are written over `before`: those of the first change since the
/// parent `id` was saved are kept.
pub async fn keep_saved(
    engine: &AEngine,
    guild_id: &str,
    id: &str,
    before: &[Value],
) -> Result<(), Failure> {
    let before = serde_json::to_string(before)?;
    let kept: RedisResult<()> = connection(engine)?.hset_nx(key(guild_id), id, before).await;
    kept.map_err(unavailable)
}

/// The rows of the parent `id` when it was last saved; `None` when none was written
/// since.
pub async fn last_saved(
    engine: &AEngine,
    guild_id: &str,
    id: &str,
) -> Result<Option<Vec<Value>>, Failure> {
    let kept: RedisResult<Option<String>> = connection(engine)?.hget(key(guild_id), id).await;
    let kept = kept.map_err(unavailable)?;
    Ok(kept.map(|kept| {
        serde_json::from_str(&kept)
            .inspect_err(|error| tracing::warn!(%error, id, "lignes enregistrées illisibles"))
            .unwrap_or_default()
    }))
}

/// Whether `now`, the rows of the parent `id`, aren't those it was last saved with.
pub async fn have_changed(
    engine: &AEngine,
    guild_id: &str,
    id: &str,
    now: &[Value],
) -> Result<bool, Failure> {
    let saved = last_saved(engine, guild_id, id).await?;
    Ok(saved.is_some_and(|saved| saved != now))
}

/// The parent `id` was saved with its rows, or removed. Should that fail, it is only
/// offered to be saved once more.
pub async fn settle_parent(engine: &AEngine, guild_id: &str, id: &str) {
    let settled = async {
        let done: RedisResult<()> = connection(engine)?.hdel(key(guild_id), id).await;
        done.map_err(unavailable)
    };
    if settled.await.is_err() {
        tracing::warn!(guild_id, id, "enregistré, mais encore noté comme modifié");
    }
}
