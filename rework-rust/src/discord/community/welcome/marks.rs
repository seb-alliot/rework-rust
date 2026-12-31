//! What must be done once for an arrival, a departure or a boost, although Discord may
//! tell of it again after a cut: kept in Redis, a restart doesn't forget it.
use redis::{AsyncCommands, ExistenceCheck, RedisResult, SetExpiry, SetOptions};
use runique::prelude::{AEngine, tracing};

use base_redis::{
    connection::shared_redis,
    shared_with_bot::{forget_key, keep, kept},
};

const DAY: u64 = 24 * 3600;
const TEN_MINUTES: u64 = 600;

/// Keeps for this pass what `name` says; `false` when it was done already. Redis silent,
/// it is done: twice is rarer than never.
async fn is_first(engine: &AEngine, name: String, seconds: u64) -> bool {
    let Some(mut redis) = shared_redis(engine) else {
        return true;
    };
    let only_first = SetOptions::default()
        .conditional_set(ExistenceCheck::NX)
        .with_expiration(SetExpiry::EX(seconds));
    let set: RedisResult<Option<String>> = redis.set_options(&name, "1", only_first).await;
    match set {
        Ok(set) => set.is_some(),
        Err(error) => {
            tracing::warn!(%error, name, "accueil impossible à réserver");
            true
        }
    }
}

/// `joined_at` tells two arrivals of a same member apart.
pub async fn claim_arrival(
    engine: &AEngine,
    guild_id: &str,
    user_id: &str,
    joined_at: &str,
) -> bool {
    let name = format!("welcome-arrival:{guild_id}:{user_id}:{joined_at}");
    is_first(engine, name, DAY).await
}

fn departure(guild_id: &str, user_id: &str) -> String {
    format!("welcome-departure:{guild_id}:{user_id}")
}

/// Discord doesn't date a departure: the next arrival frees it.
pub async fn claim_departure(engine: &AEngine, guild_id: &str, user_id: &str) -> bool {
    is_first(engine, departure(guild_id, user_id), TEN_MINUTES).await
}

pub async fn claim_boost(engine: &AEngine, guild_id: &str, user_id: &str, since: i64) -> bool {
    let name = format!("welcome-boost:{guild_id}:{user_id}:{since}");
    is_first(engine, name, DAY).await
}

fn refusal(guild_id: &str, user_id: &str) -> String {
    format!("welcome-refused:{guild_id}:{user_id}")
}

/// Remembers who was turned away: the TypeScript bot forgets it after a minute, or when it
/// restarts, and nobody says goodbye to them.
pub async fn remember_refusal(engine: &AEngine, guild_id: &str, user_id: &str) {
    keep(engine, &refusal(guild_id, user_id), &true, DAY).await;
}

pub async fn was_refused(engine: &AEngine, guild_id: &str, user_id: &str) -> bool {
    kept(engine, &refusal(guild_id, user_id)).await.is_some()
}

/// Forgets what the last stay of the member left, now that they are let in.
pub async fn forget_last_stay(engine: &AEngine, guild_id: &str, user_id: &str) {
    forget_key(engine, &refusal(guild_id, user_id)).await;
    forget_key(engine, &departure(guild_id, user_id)).await;
}
