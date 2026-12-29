//! What the bot keeps in Redis to spare the database.
use redis::{AsyncCommands, RedisResult, aio::ConnectionManager};
use runique::prelude::{
    AEngine, Serialize, Utc,
    serde_json::{self, Value},
    tracing,
};
use serde::de::{DeserializeOwned, IgnoredAny};

use base_bot::told::memory;
use base_database::redis_db::shared_redis;

/// The list of a server's keys lasts a day after its last write.
const INDEX_KEPT_SECONDS: i64 = 24 * 3600;

/// Makes the bot read a server again, as it does itself after every write of
/// the dashboard: what is kept in Redis is dropped here, and the bot drops
/// what it holds in its own memory. Without the bot, its memory starts empty
/// anyway.
///
/// Dropping Redis alone isn't enough: the bot would keep acting on its memory
/// until each key expires.
pub async fn forget_server_at_once(engine: &AEngine, guild_id: &str) {
    if let Some(mut redis) = shared_redis(engine)
        && let Err(error) = forget_keys(&mut redis, guild_id).await
    {
        tracing::warn!(%error, guild_id, "cache du bot impossible à vider");
    }
    if let Err(why) = memory::forget_server(guild_id).await {
        tracing::warn!(why, guild_id, "mémoire du bot impossible à vider");
    }
}

/// What the bot or this server kept under `key`, as JSON. Without Redis
/// nothing is kept.
pub async fn kept(engine: &AEngine, key: &str) -> Option<Value> {
    kept_as(engine, key).await
}

/// The same read as `T`. What has another shape counts as nothing kept.
pub async fn kept_as<T: DeserializeOwned>(engine: &AEngine, key: &str) -> Option<T> {
    serde_json::from_str(&text_under(engine, key).await?).ok()
}

/// The same as its JSON text, ready to be sent. A text that isn't JSON counts
/// as nothing kept.
pub async fn kept_text(engine: &AEngine, key: &str) -> Option<String> {
    let text = text_under(engine, key).await?;
    serde_json::from_str::<IgnoredAny>(&text).ok()?;
    Some(text)
}

async fn text_under(engine: &AEngine, key: &str) -> Option<String> {
    let mut redis = shared_redis(engine)?;
    let kept: RedisResult<Option<String>> = redis.get(key).await;
    match kept {
        Ok(kept) => kept,
        Err(error) => {
            tracing::warn!(%error, key, "cache du bot illisible");
            None
        }
    }
}

/// Keeps `value` under `key` for `seconds`, as the bot's `cache.set`: a key
/// of a server is listed with those `forget_server_at_once` empties.
pub async fn keep<T: Serialize + ?Sized>(engine: &AEngine, key: &str, value: &T, seconds: u64) {
    match serde_json::to_string(value) {
        Ok(text) => keep_text(engine, key, &text, seconds).await,
        Err(error) => tracing::warn!(%error, key, "valeur impossible à écrire en JSON"),
    }
}

/// The same for a value already written as JSON text.
pub async fn keep_text(engine: &AEngine, key: &str, text: &str, seconds: u64) {
    let Some(mut redis) = shared_redis(engine) else {
        return;
    };
    if let Err(error) = keep_key(&mut redis, key, text, seconds).await {
        tracing::warn!(%error, key, "cache du bot impossible à écrire");
    }
}

/// Forgets what is kept under `key` alone, when a whole server isn't to be read
/// again.
pub async fn forget_key(engine: &AEngine, key: &str) {
    let Some(mut redis) = shared_redis(engine) else {
        return;
    };
    let forgotten: RedisResult<usize> = redis.del(key).await;
    if let Err(error) = forgotten {
        tracing::warn!(%error, key, "cache du bot impossible à vider");
    }
}

async fn keep_key(
    redis: &mut ConnectionManager,
    key: &str,
    text: &str,
    seconds: u64,
) -> RedisResult<()> {
    let _: () = redis.set_ex(key, text, seconds).await?;
    let server = key
        .strip_prefix("guild:")
        .and_then(|rest| rest.split_once(':'))
        .map(|(guild_id, _)| guild_id)
        .filter(|guild_id| !guild_id.is_empty());
    let Some(guild_id) = server else {
        return Ok(());
    };
    // The score of a listed key is when it expires: each write drops the
    // expired ones.
    let index = format!("guild-keys:{guild_id}");
    let now = Utc::now().timestamp_millis();
    let expires = now + i64::try_from(seconds).unwrap_or(0) * 1000;
    let _: usize = redis.zadd(index.as_str(), key, expires).await?;
    let _: usize = redis.zrembyscore(index.as_str(), "-inf", now).await?;
    let _: bool = redis.expire(index.as_str(), INDEX_KEPT_SECONDS).await?;
    Ok(())
}

async fn forget_keys(redis: &mut ConnectionManager, guild_id: &str) -> RedisResult<()> {
    // The bot lists there the keys it writes for the server.
    let index = format!("guild-keys:{guild_id}");
    let keys: Vec<String> = redis.zrange(index.as_str(), 0, -1).await?;
    if keys.is_empty() {
        return Ok(());
    }
    // Out of the list first: a key written meanwhile is listed again, and the
    // next write still finds it.
    let _: usize = redis.zrem(index.as_str(), keys.as_slice()).await?;
    let _: usize = redis.del(keys.as_slice()).await?;
    Ok(())
}
