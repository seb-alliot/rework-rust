//! Which of the two bots answers. Both are connected with the same token and hear the
//! same things: a Redis set lists what this one took over, a module by its key or a
//! command by its name (`/ping`). What isn't there stays with the TypeScript bot, and
//! without Redis everything does: the other half is
//! `apps/bot/src/services/core/rustOwnership.ts`.
use std::sync::{PoisonError, RwLock};

use redis::{AsyncCommands, ExistenceCheck, RedisError, RedisResult, SetExpiry, SetOptions};
use runique::prelude::{AEngine, Duration, HashMap, HashSet, LazyLock, tokio, tracing};

use base_redis::{asked_of_bot::taken_over, connection::shared_redis};

/// Longer than an interaction stays open.
const CLAIM_SECONDS: u64 = 900;
/// As the TypeScript bot, for both to see a change at about the same time.
const REFRESH_PERIOD: Duration = Duration::from_secs(10);

/// The list, in memory for what happens at every message.
#[derive(Default)]
struct Taken {
    names: HashSet<String>,
    /// How many times each was taken over since this bot started.
    times: HashMap<String, u32>,
}

impl Taken {
    fn become_those(&mut self, names: HashSet<String>) {
        for name in names.difference(&self.names) {
            *self.times.entry(name.clone()).or_default() += 1;
        }
        self.names = names;
    }
}

static TAKEN: LazyLock<RwLock<Taken>> = LazyLock::new(RwLock::default);

/// Whether this bot took over the module, up to ten seconds late.
pub fn has(module: &str) -> bool {
    let taken = TAKEN.read().unwrap_or_else(PoisonError::into_inner);
    taken.names.contains(module)
}

/// How many times this bot took the module over. What it remembered at the time before is
/// out of date: the TypeScript bot had the module in between.
pub fn times_taken(module: &str) -> u32 {
    let taken = TAKEN.read().unwrap_or_else(PoisonError::into_inner);
    taken.times.get(module).copied().unwrap_or(0)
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
        Some(mut redis) => redis.smembers(taken_over()).await,
        None => Ok(HashSet::new()),
    };
    let mut taken = TAKEN.write().unwrap_or_else(PoisonError::into_inner);
    let names = read.unwrap_or_else(|error: RedisError| {
        if !taken.names.is_empty() {
            tracing::warn!(%error, "partage des deux bots illisible, tout est laissé au bot TypeScript");
        }
        HashSet::new()
    });
    taken.become_those(names);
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
    let taken: RedisResult<Vec<bool>> = redis.smismember(taken_over(), names).await;
    match taken {
        Ok(taken) => {
            let is_ours = taken.contains(&true);
            // Just taken over, or given back: what happens next must go to the right bot.
            let has_module = module.and(taken.last().copied());
            if module.map(has) != has_module {
                refresh(engine).await;
            }
            is_ours
        }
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
            redis.sadd(taken_over(), names).await?
        } else {
            redis.srem(taken_over(), names).await?
        };
    }
    let mut taken: Vec<String> = redis.smembers(taken_over()).await?;
    taken.sort();
    Ok(taken)
}
