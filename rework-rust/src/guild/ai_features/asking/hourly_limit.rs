//! How many times in an hour a key may be used, counted with the bot: in Redis, one counter
//! by hour under the bot's own names. Without Redis, this server counts alone.
use std::sync::{Mutex, PoisonError};

use redis::{AsyncCommands, RedisResult, aio::ConnectionManager};
use runique::prelude::*;

use base_database::redis_db::shared_redis;

const HOUR: i64 = 3_600_000;

/// When each key was used in the last hour, in milliseconds.
static USED_HERE: LazyLock<Mutex<HashMap<String, Vec<i64>>>> = LazyLock::new(Mutex::default);

/// Counts one more use of `key`; false once `most` are reached.
pub(super) async fn is_allowed(engine: &AEngine, key: &str, most: i64) -> bool {
    let now = Utc::now().timestamp_millis();
    let Some(mut redis) = shared_redis(engine) else {
        return is_allowed_here(key, most, now);
    };
    match count(&mut redis, key, now).await {
        Ok(count) => count <= most,
        Err(error) => {
            tracing::warn!(%error, key, "compteur partagé des demandes d'IA indisponible");
            is_allowed_here(key, most, now)
        }
    }
}

async fn count(redis: &mut ConnectionManager, key: &str, now: i64) -> RedisResult<i64> {
    let counter = format!("ratelimit:{key}:{}", now / HOUR);
    let count: i64 = redis.incr(counter.as_str(), 1).await?;
    if count == 1 {
        let _: bool = redis.pexpire(counter.as_str(), HOUR).await?;
    }
    Ok(count)
}

fn is_allowed_here(key: &str, most: i64, now: i64) -> bool {
    let mut used = USED_HERE.lock().unwrap_or_else(PoisonError::into_inner);
    let uses = used.entry(key.to_string()).or_default();
    uses.retain(|at| now - at < HOUR);
    let is_allowed = i64::try_from(uses.len()).is_ok_and(|count| count < most);
    if is_allowed {
        uses.push(now);
    }
    is_allowed
}
