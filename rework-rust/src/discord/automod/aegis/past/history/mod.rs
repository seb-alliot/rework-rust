//! What AegisAI didn't see: the messages from before it was turned on, or written while the
//! bot or AegisAI was away. They are counted, and nothing else.
//!
//! `analyzed_until` moves on every minute while AegisAI answers. A hole becomes a range to
//! read in `history_sync`, with where the reading is: one range at a time, one server at a
//! time, and the queue almost empty for what is written now.
// Bot: aegisHistory.ts.
mod kept;

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use runique::prelude::*;

use self::kept::{State, forget_first_range, load, move_on, save};
use super::{PAGE, Reading, channels::readable};
use crate::{
    AUTOMOD,
    aegis::{
        api::{self, Models},
        queue::{self, Purpose},
        settings::{self, Settings},
    },
    refused,
};
use base_discord::{
    DiscordError,
    requests::messages::{self, Page},
    server_content::server,
};
use base_writing::format::created_at_of_id;
use discord_shared::{failures::Failed, owner, servers};
use entities_protection::aegis_config::Entity;
use guild_core::network::data_server;

const MOST_WAITING: usize = 50;
const BETWEEN_PAGES: Duration = Duration::from_millis(500);
/// Between two tries once AegisAI failed.
const BETWEEN_TRIES: Duration = Duration::from_secs(30);
const BETWEEN_LOOKS: Duration = Duration::from_secs(1);

static IS_READING: AtomicBool = AtomicBool::new(false);

/// Gives the place back however the reading ends.
struct Reader;

impl Drop for Reader {
    fn drop(&mut self) {
        IS_READING.store(false, Ordering::Relaxed);
    }
}

pub async fn tick(engine: &AEngine) -> Result<(), Failed> {
    /// How many times the module had been taken over at the last tick.
    static TIMES: AtomicU32 = AtomicU32::new(0);

    if !api::is_healthy() {
        return Ok(());
    }
    let db = &engine.db;
    let mut to_read = Vec::new();
    for row in search!(Entity => Enabled eq true).all(db).await? {
        let guild_id = row.guild_id.as_str();
        // The own settings of a server that shares those of another aren't used.
        if !servers::is_served_here(guild_id)
            || data_server(db, guild_id).await != guild_id
            || !settings::is_counted(engine, guild_id).await
        {
            continue;
        }
        if move_on(db, &row).await? {
            to_read.push(row.guild_id);
        }
    }
    // Just taken over, the TypeScript bot may still be reading: the next tick will do.
    let times = owner::times_taken(AUTOMOD);
    let is_new = TIMES.swap(times, Ordering::Relaxed) != times;
    if !is_new && !to_read.is_empty() && !IS_READING.swap(true, Ordering::Relaxed) {
        let engine = engine.clone();
        tokio::spawn(async move {
            let _reader = Reader;
            for guild_id in to_read {
                // What was read is kept: the next tick goes on.
                if let Err(error) = read_first_range(&engine, &guild_id).await {
                    tracing::warn!(?error, guild_id, "rattrapage AegisAI interrompu");
                }
            }
        });
    }
    Ok(())
}

async fn read_first_range(engine: &AEngine, guild_id: &str) -> Result<(), Failed> {
    let db = &engine.db;
    if !servers::is_still_served(guild_id).await {
        return Ok(());
    }
    let mut state = load(db, guild_id).await?;
    let Some(range) = state.ranges.first().copied() else {
        return Ok(());
    };
    tracing::info!(guild_id, from = range.0, to = range.1, "rattrapage AegisAI");
    if !read_range(engine, guild_id, range, &mut state).await? {
        return Ok(());
    }
    forget_first_range(db, guild_id).await?;
    tracing::info!(guild_id, "rattrapage AegisAI terminé");
    Ok(())
}

/// `false` when it was stopped: AegisAI turned off, the counts refused, or the module given
/// back to the TypeScript bot.
async fn read_range(
    engine: &AEngine,
    guild_id: &str,
    (from, to): (i64, i64),
    state: &mut State,
) -> Result<bool, Failed> {
    let server = server::server(guild_id).await.map_err(refused)?;
    let Some(server) = (*server).as_ref() else {
        return Ok(false);
    };
    let mut reading = Reading::of(engine, server, Purpose::Past);
    for channel in readable(server).await? {
        let done: Option<u64> = state.done_through.as_deref().and_then(|id| id.parse().ok());
        if done.is_some_and(|done| channel.id <= done) {
            continue;
        }
        let channel_id = channel.id.to_string();
        let under_way = state.before.take();
        let mut before = under_way
            .filter(|_| state.channel_id.as_deref() == Some(channel_id.as_str()))
            .unwrap_or_else(|| first_id_at(to));
        let last = channel.last_message_id.as_deref().and_then(written_at);
        // Nothing was written there since the start of the range.
        let mut is_over = last.is_some_and(|last| last < from);
        while !is_over {
            let Some(settings) = wait_for_room(engine, guild_id).await? else {
                return Ok(false);
            };
            let page = match messages::history(&channel_id, PAGE, Page::Before(&before)).await {
                Ok(page) => page,
                Err(error @ DiscordError::Refused(_)) => {
                    tracing::warn!(%error, guild_id, channel_id, "salon illisible, ignoré");
                    break;
                }
                Err(error) => return Err(refused(error)),
            };
            for message in &page {
                if written_at(&message.id).is_none_or(|at| at < from) {
                    continue;
                }
                if let Some(job) = reading.job_of(&channel, message, &settings).await? {
                    queue::add(engine, job).await;
                }
            }
            let Some(oldest) = page.last() else {
                break;
            };
            before.clone_from(&oldest.id);
            state.channel_id = Some(channel_id.clone());
            state.before = Some(before.clone());
            save(&engine.db, guild_id, state).await?;
            is_over =
                page.len() < usize::from(PAGE) || written_at(&oldest.id).is_none_or(|at| at < from);
            if !is_over {
                tokio::time::sleep(BETWEEN_PAGES).await;
            }
        }
        state.done_through = Some(channel_id);
        state.channel_id = None;
        state.before = None;
    }
    Ok(true)
}

/// When the message was written, in milliseconds.
fn written_at(id: &str) -> Option<i64> {
    created_at_of_id(id).map(|at| at.and_utc().timestamp_millis())
}

/// The smallest identifier Discord could give at that moment.
fn first_id_at(at: i64) -> String {
    const DISCORD_STARTED_MS: i64 = 1_420_070_400_000;
    let since = u64::try_from(at - DISCORD_STARTED_MS).unwrap_or(0);
    (since << 22).to_string()
}

/// Waits for AegisAI to answer and for the queue to be almost empty. `None` to stop there.
async fn wait_for_room(engine: &AEngine, guild_id: &str) -> Result<Option<Arc<Settings>>, DbErr> {
    loop {
        if !owner::has(AUTOMOD) || !settings::is_counted(engine, guild_id).await {
            return Ok(None);
        }
        let Some(settings) = settings::when_on(&engine.db, guild_id).await? else {
            return Ok(None);
        };
        if !api::is_healthy() {
            // Nothing written now, only a try tells whether AegisAI is back.
            tokio::time::sleep(BETWEEN_TRIES).await;
            let both = Models {
                toxicity: true,
                emotion: true,
            };
            if let Err(why) = api::score("ok", false, both).await {
                tracing::debug!(%why, "AegisAI toujours en échec");
            }
            continue;
        }
        if queue::depth() < MOST_WAITING {
            return Ok(Some(settings));
        }
        tokio::time::sleep(BETWEEN_LOOKS).await;
    }
}
