//! The roles a bot gives by itself, without the staff: the reward of a quest, a birthday.
//! Discord tells of them as of any other, and no automation must take them for the gesture of
//! somebody. Told here for half a minute: the bot that gives the role may not be the one that
//! runs the automations. `roleEcho.ts` is the other side.
use redis::{AsyncCommands, RedisResult};
use runique::prelude::{AEngine, tracing};

use crate::{
    connection::shared_redis,
    shared_with_bot::{forget_key, keep_text},
};

const KEPT_SECONDS: u64 = 30;

fn key(guild_id: &str, user_id: &str, role_id: &str) -> String {
    format!("workflow-echo:{guild_id}:{user_id}:{role_id}:added")
}

/// To call before the role is given, and only when the member doesn't have it yet.
pub async fn expect(engine: &AEngine, guild_id: &str, user_id: &str, role_id: &str) {
    let key = key(guild_id, user_id, role_id);
    keep_text(engine, &key, "1", KEPT_SECONDS).await;
}

/// The role wasn't given in the end.
pub async fn forget(engine: &AEngine, guild_id: &str, user_id: &str, role_id: &str) {
    forget_key(engine, &key(guild_id, user_id, role_id)).await;
}

/// Whether a bot just gave the role by itself; answers once.
pub async fn take(engine: &AEngine, guild_id: &str, user_id: &str, role_id: &str) -> bool {
    let Some(mut redis) = shared_redis(engine) else {
        return false;
    };
    let told: RedisResult<Option<String>> = redis.get_del(key(guild_id, user_id, role_id)).await;
    match told {
        Ok(told) => told.is_some(),
        Err(error) => {
            tracing::warn!(%error, guild_id, user_id, role_id, "origine d'un rôle illisible");
            false
        }
    }
}
