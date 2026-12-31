//! What Discord's own AutoMod just did to a member, for the filters of Kotbo not to do it
//! twice. Kept in Redis: the TypeScript bot, which still has the protection against raids,
//! reads it too.
// Bot: discordAutoModMarks.ts, with the same key and the same fields.
use redis::{AsyncCommands, RedisResult, pipe};
use runique::prelude::{AEngine, tracing};

use base_redis::connection::shared_redis;

/// From the last thing Discord did.
const KEPT_SECONDS: i64 = 30;
/// The heavier, the further. The filters rank a quarantine otherwise between themselves.
const BY_WEIGHT: [&str; 7] = [
    "DELETE", "WARN", "TIMEOUT", "KICK", "SOFTBAN", "JAIL", "BAN",
];

pub struct Mark<'a> {
    /// The heaviest the member got for it.
    pub action: &'static str,
    /// Whether the message was held back.
    pub is_blocked: bool,
    pub channel_id: Option<&'a str>,
    pub message_id: Option<&'a str>,
}

fn key_of(guild_id: &str, user_id: &str) -> String {
    format!("automod:discord-mark:{guild_id}:{user_id}")
}

fn weight_of(action: &str) -> Option<usize> {
    BY_WEIGHT.iter().position(|known| *known == action)
}

/// Adds to what Discord did lately. Each thing has its own field: the two bots, or two
/// events at once, never undo what the other wrote.
pub async fn add(engine: &AEngine, guild_id: &str, user_id: &str, mark: Mark<'_>) {
    let Some(mut redis) = shared_redis(engine) else {
        return;
    };
    let key = key_of(guild_id, user_id);
    let mut fields = vec![(format!("did:{}", mark.action), "1")];
    if mark.is_blocked {
        fields.push(("blocked".to_string(), "1"));
    }
    let places = [("channel", mark.channel_id), ("message", mark.message_id)];
    let places = places
        .into_iter()
        .filter_map(|(name, id)| Some((name.to_string(), id?)));
    fields.extend(places);
    let added: RedisResult<()> = pipe()
        .atomic()
        .hset_multiple(&key, &fields)
        .ignore()
        .expire(&key, KEPT_SECONDS)
        .ignore()
        .query_async(&mut redis)
        .await;
    if let Err(error) = added {
        tracing::warn!(%error, guild_id, "passage de l'AutoMod Discord non noté");
    }
}

/// Whether `action` goes further than what Discord did, if anything.
pub async fn goes_further(engine: &AEngine, guild_id: &str, user_id: &str, action: &str) -> bool {
    let Some(mut redis) = shared_redis(engine) else {
        return true;
    };
    let fields: RedisResult<Vec<String>> = redis.hkeys(key_of(guild_id, user_id)).await;
    let fields = fields.unwrap_or_else(|error| {
        tracing::warn!(%error, guild_id, "passages de l'AutoMod Discord illisibles");
        Vec::new()
    });
    let done = fields.iter().filter_map(|field| field.strip_prefix("did:"));
    done.filter_map(weight_of).max() < weight_of(action)
}
