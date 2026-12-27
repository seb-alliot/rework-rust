//! What the bot keeps in Redis about a member's card, as JSON. Without Redis
//! nothing is kept: each read asks the database.
use redis::{AsyncCommands, RedisResult};
use runique::prelude::*;

use base_database::redis_db::shared_redis;

pub use super::shared_with_bot::kept as read;

/// How long the bot keeps what it computed about a card.
pub const SECONDS_KEPT: u64 = 60;

pub async fn keep<T: Serialize + ?Sized>(engine: &AEngine, key: &str, value: &T) {
    let text = match serde_json::to_string(value) {
        Ok(text) => text,
        Err(error) => {
            tracing::warn!(%error, key, "valeur impossible à écrire en JSON");
            return;
        }
    };
    let Some(mut redis) = shared_redis(engine) else {
        return;
    };
    let kept: RedisResult<()> = redis.set_ex(key, text, SECONDS_KEPT).await;
    if let Err(error) = kept {
        tracing::warn!(%error, key, "cache du bot impossible à écrire");
    }
}

pub async fn forget(engine: &AEngine, key: &str) {
    let Some(mut redis) = shared_redis(engine) else {
        return;
    };
    let forgotten: RedisResult<usize> = redis.del(key).await;
    if let Err(error) = forgotten {
        tracing::warn!(%error, key, "cache du bot impossible à vider");
    }
}
