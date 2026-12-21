//! What the bot keeps in Redis to spare the database.
use redis::{AsyncCommands, RedisResult, aio::ConnectionManager};
use runique::prelude::{AEngine, Duration, serde_json::json, tracing};

use super::redis_db::shared_redis;
use crate::bot::internal;

/// How long the bot is given to forget: the write that asks for it is done.
const LONGEST_WAIT: Duration = Duration::from_secs(5);

/// Makes the bot read a server again, as it does itself after a write of the
/// dashboard. What it also holds in its own memory lasts until it expires: a
/// minute at most for the quests.
pub async fn forget_server(engine: &AEngine, guild_id: &str) {
    let Some(mut redis) = shared_redis(engine) else {
        return;
    };
    if let Err(error) = forget_keys(&mut redis, guild_id).await {
        tracing::warn!(%error, guild_id, "cache du bot impossible à vider");
    }
}

/// The same, and what the bot holds in its own memory too: for what must
/// apply at once, such as a workflow just turned on. Without the bot, its
/// memory starts empty anyway.
pub async fn forget_server_at_once(engine: &AEngine, guild_id: &str) {
    forget_server(engine, guild_id).await;
    let server = json!({ "guildId": guild_id });
    if let Err(why) = internal::tell("guild-cache/forget", &server, LONGEST_WAIT).await {
        tracing::warn!(why, guild_id, "mémoire du bot impossible à vider");
    }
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
