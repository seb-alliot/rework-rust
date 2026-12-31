//! The queue in Redis: a list of what waits, and one of what is under way, put back when
//! the bot starts again. The text of a message has nothing to do there once scored.
use redis::{AsyncCommands, Direction, RedisResult, aio::ConnectionManager, pipe};
use runique::prelude::{AEngine, serde_json, tracing};

use super::Job;
use base_redis::connection::shared_redis;
use base_settings::SETTINGS;

/// Nobody left to empty the queue, the texts go away by themselves.
const KEPT_SECONDS: i64 = 24 * 60 * 60;

/// One queue by application: two bots may share a Redis.
fn waiting() -> String {
    format!("aegis-waiting:{}", SETTINGS.discord_client_id)
}

fn under_way() -> String {
    format!("aegis-under-way:{}", SETTINGS.discord_client_id)
}

/// `false` when Redis couldn't take it: it is then for the memory.
pub async fn add(engine: &AEngine, job: &Job) -> bool {
    let (Some(mut redis), Ok(text)) = (shared_redis(engine), serde_json::to_string(job)) else {
        return false;
    };
    let added: RedisResult<()> = pipe()
        .atomic()
        .lpush(waiting(), text)
        .expire(waiting(), KEPT_SECONDS)
        .query_async(&mut redis)
        .await;
    added
        .inspect_err(|error| tracing::warn!(%error, "message à analyser gardé en mémoire"))
        .is_ok()
}

/// The oldest, and what names it until [`forget`].
pub async fn take(engine: &AEngine) -> Option<(Job, String)> {
    let mut redis = shared_redis(engine)?;
    loop {
        let text = move_oldest(&mut redis, waiting(), under_way()).await?;
        match serde_json::from_str(&text) {
            Ok(job) => {
                let kept: RedisResult<bool> = redis.expire(under_way(), KEPT_SECONDS).await;
                if let Err(error) = kept {
                    tracing::debug!(%error, "durée de la file AegisAI non posée");
                }
                return Some((job, text));
            }
            Err(error) => {
                tracing::error!(%error, "message à analyser illisible");
                forget(engine, &text).await;
            }
        }
    }
}

async fn move_oldest(redis: &mut ConnectionManager, from: String, to: String) -> Option<String> {
    let moved: RedisResult<Option<String>> = redis
        .lmove(from, to, Direction::Right, Direction::Left)
        .await;
    moved.unwrap_or_else(|error| {
        tracing::debug!(%error, "file AegisAI illisible");
        None
    })
}

pub async fn forget(engine: &AEngine, text: &str) {
    let Some(mut redis) = shared_redis(engine) else {
        return;
    };
    let forgotten: RedisResult<usize> = redis.lrem(under_way(), 1, text).await;
    if let Err(error) = forgotten {
        tracing::warn!(%error, "message analysé non retiré de la file");
    }
}

/// What a stop cut comes first, in the order it was in.
pub async fn put_back(engine: &AEngine) {
    let Some(mut redis) = shared_redis(engine) else {
        return;
    };
    loop {
        let moved: RedisResult<Option<String>> = redis
            .lmove(under_way(), waiting(), Direction::Left, Direction::Right)
            .await;
        match moved {
            Ok(Some(_)) => {}
            Ok(None) => return,
            Err(error) => {
                tracing::warn!(%error, "analyses interrompues non reprises");
                return;
            }
        }
    }
}

/// How many wait, `None` when Redis can't say.
pub async fn count(engine: &AEngine) -> Option<usize> {
    let mut redis = shared_redis(engine)?;
    let count: RedisResult<usize> = redis.llen(waiting()).await;
    count.ok()
}
