//! The identifiers Discord has no account for: it isn't asked again each time
//! a page shows them. The bot kept nothing of the kind, and asked every time.
use redis::{AsyncCommands, RedisResult};
use runique::prelude::{AEngine, HashSet, tracing};

use crate::common::database::redis_db::shared_redis;

/// An identifier without an account doesn't get one later: a day only spares
/// Redis from keeping them for ever.
const KEPT_SECONDS: u64 = 24 * 3600;

fn key(user_id: &str) -> String {
    format!("discord:unknown-account:{user_id}")
}

/// Those of `user_ids` known to have no account. Without Redis, none is.
pub async fn unknown_among(engine: &AEngine, user_ids: &[&str]) -> HashSet<String> {
    if user_ids.is_empty() {
        return HashSet::new();
    }
    let Some(mut redis) = shared_redis(engine) else {
        return HashSet::new();
    };
    let keys: Vec<String> = user_ids.iter().map(|id| key(id)).collect();
    let kept: RedisResult<Vec<Option<String>>> = redis.mget(keys).await;
    match kept {
        Ok(kept) => user_ids
            .iter()
            .zip(kept)
            .filter(|(_, kept)| kept.is_some())
            .map(|(id, _)| (*id).to_string())
            .collect(),
        Err(error) => {
            tracing::warn!(%error, "comptes introuvables illisibles");
            HashSet::new()
        }
    }
}

pub async fn remember(engine: &AEngine, user_id: &str) {
    let Some(mut redis) = shared_redis(engine) else {
        return;
    };
    let kept: RedisResult<()> = redis.set_ex(key(user_id), "1", KEPT_SECONDS).await;
    if let Err(error) = kept {
        tracing::warn!(%error, "compte introuvable non retenu");
    }
}
