//! Which of the two bots answers. Both are connected with the same token and hear the
//! same things: a Redis set lists what this one took over, a module by its key or a
//! command by its name (`/ping`). What isn't there stays with the TypeScript bot, and
//! without Redis everything does: the other half is
//! `apps/bot/src/services/core/rustOwnership.ts`.
use std::sync::{PoisonError, RwLock};

use redis::{AsyncCommands, ExistenceCheck, RedisError, RedisResult, SetExpiry, SetOptions};
use runique::prelude::{AEngine, Duration, HashSet, LazyLock, tokio, tracing};

use base_redis::connection::shared_redis;
use base_settings::SETTINGS;

/// Longer than an interaction stays open.
const CLAIM_SECONDS: u64 = 900;
/// As the TypeScript bot, for both to see a change at about the same time.
const REFRESH_PERIOD: Duration = Duration::from_secs(10);

/// The list, in memory for what happens at every message.
static TAKEN: LazyLock<RwLock<HashSet<String>>> = LazyLock::new(RwLock::default);

fn list() -> String {
    format!("discord-owner:{}", SETTINGS.discord_client_id)
}

/// Whether this bot took over the module, up to ten seconds late.
pub fn has(module: &str) -> bool {
    let taken = TAKEN.read().unwrap_or_else(PoisonError::into_inner);
    taken.contains(module)
}

/// Reads the list now, then every ten seconds.
pub async fn keep_read(engine: AEngine) {
    refresh(&engine).await;
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(REFRESH_PERIOD).await;
            refresh(&engine).await;
        }
    });
}

/// A list that can't be read counts as empty: the TypeScript bot then takes all back.
async fn refresh(engine: &AEngine) {
    let read: RedisResult<HashSet<String>> = match shared_redis(engine) {
        Some(mut redis) => redis.smembers(list()).await,
        None => Ok(HashSet::new()),
    };
    let mut taken = TAKEN.write().unwrap_or_else(PoisonError::into_inner);
    *taken = read.unwrap_or_else(|error: RedisError| {
        if !taken.is_empty() {
            tracing::warn!(%error, "partage des deux bots illisible, tout est laissé au bot TypeScript");
        }
        HashSet::new()
    });
}

/// Whether this bot took over the command, or the module, as the list says right now.
/// Without Redis, it took over nothing.
pub async fn is_ours(engine: &AEngine, command: Option<&str>, module: Option<&str>) -> bool {
    let Some(mut redis) = shared_redis(engine) else {
        return false;
    };
    let mut names: Vec<String> = command.map(|name| format!("/{name}")).into_iter().collect();
    names.extend(module.map(str::to_string));
    if names.is_empty() {
        return false;
    }
    let taken: RedisResult<Vec<bool>> = redis.smismember(list(), names).await;
    match taken {
        Ok(taken) => taken.contains(&true),
        Err(error) => {
            tracing::warn!(%error, "partage des deux bots illisible");
            false
        }
    }
}

/// Keeps the interaction for this bot; `false` when the other one has it already.
pub async fn claim(engine: &AEngine, interaction_id: &str) -> bool {
    let Some(mut redis) = shared_redis(engine) else {
        return false;
    };
    let only_first = SetOptions::default()
        .conditional_set(ExistenceCheck::NX)
        .with_expiration(SetExpiry::EX(CLAIM_SECONDS));
    let key = format!("interaction:{interaction_id}");
    let set: RedisResult<Option<String>> = redis.set_options(key, "rust", only_first).await;
    match set {
        Ok(set) => set.is_some(),
        Err(error) => {
            tracing::warn!(%error, "interaction impossible à réserver");
            false
        }
    }
}

/// Takes `names` over from the TypeScript bot, or gives them back; tells what this bot
/// then has.
pub async fn share(
    engine: &AEngine,
    names: &[String],
    takes: bool,
) -> Result<Vec<String>, RedisError> {
    let Some(mut redis) = shared_redis(engine) else {
        return Err((redis::ErrorKind::Client, "Redis n'est pas réglé").into());
    };
    if !names.is_empty() {
        let _: usize = if takes {
            redis.sadd(list(), names).await?
        } else {
            redis.srem(list(), names).await?
        };
    }
    let mut taken: Vec<String> = redis.smembers(list()).await?;
    taken.sort();
    Ok(taken)
}
