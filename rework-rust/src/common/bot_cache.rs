//! What the bot keeps in Redis to spare the database.
use redis::{AsyncCommands, RedisResult, aio::ConnectionManager};
use runique::prelude::{AEngine, tracing};

use super::redis_db::shared_redis;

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
