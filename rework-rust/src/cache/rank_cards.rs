//! What the bot keeps in Redis about a member's card, as JSON. Without Redis
//! nothing is kept: each read asks the database.
use redis::{AsyncCommands, RedisResult};
use runique::prelude::serde_json::Value;
use runique::prelude::*;

use crate::common::redis_db::shared_redis;

/// How long the bot keeps what it computed about a card.
pub const SECONDS_KEPT: u64 = 60;

pub async fn read(engine: &AEngine, key: &str) -> Option<Value> {
    let mut redis = shared_redis(engine)?;
    let kept: RedisResult<Option<String>> = redis.get(key).await;
    match kept {
        Ok(kept) => serde_json::from_str(&kept?).ok(),
        Err(error) => {
            tracing::warn!(%error, key, "cache du bot illisible");
            None
        }
    }
}

pub async fn keep(engine: &AEngine, key: &str, value: &Value) {
    let Some(mut redis) = shared_redis(engine) else {
        return;
    };
    let kept: RedisResult<()> = redis.set_ex(key, value.to_string(), SECONDS_KEPT).await;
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
