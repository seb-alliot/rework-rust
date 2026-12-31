//! The delays under way, in Redis: a restart doesn't lose them.
use redis::{AsyncCommands, RedisError, aio::ConnectionManager};
use runique::prelude::{AEngine, Deserialize, HashMap, Serialize, serde_json, tracing};

use super::caught::Caught;
use base_redis::connection::shared_redis;
use base_settings::SETTINGS;
use discord_shared::checks::failures::Failed;

/// The delay a member has to say that they wrote in the trap by mistake.
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Grace {
    pub caught: Caught,
    /// The message with the button, once posted.
    pub notice_id: Option<String>,
    pub seconds: i64,
    /// In milliseconds. It tells this delay from another of the same member, too.
    pub due_at: i64,
}

/// One list by application: two bots may share a Redis.
fn list() -> String {
    format!("honeypot-graces:{}", SETTINGS.discord_client_id)
}

fn opened(engine: &AEngine) -> Result<ConnectionManager, Failed> {
    shared_redis(engine).ok_or(Failed::Undelivered("Redis n'est pas réglé"))
}

fn silent(error: RedisError) -> Failed {
    tracing::error!(%error, "délais du salon piège hors d'atteinte");
    Failed::Undelivered("Redis ne répond pas")
}

fn written(grace: &Grace) -> Result<String, Failed> {
    serde_json::to_string(grace).map_err(|_| Failed::Undelivered("délai impossible à écrire"))
}

fn read_from(key: &str, text: &str) -> Option<Grace> {
    serde_json::from_str(text)
        .inspect_err(|error| tracing::error!(%error, key, "délai du salon piège illisible"))
        .ok()
}

/// `false` when the member has a delay already.
pub async fn add(engine: &AEngine, key: &str, grace: &Grace) -> Result<bool, Failed> {
    let mut redis = opened(engine)?;
    let added = redis.hset_nx(list(), key, written(grace)?).await;
    added.map_err(silent)
}

pub async fn change(engine: &AEngine, key: &str, grace: &Grace) -> Result<(), Failed> {
    let mut redis = opened(engine)?;
    let changed: Result<usize, RedisError> = redis.hset(list(), key, written(grace)?).await;
    changed.map(|_| ()).map_err(silent)
}

pub async fn read(engine: &AEngine, key: &str) -> Result<Option<Grace>, Failed> {
    let mut redis = opened(engine)?;
    let text: Option<String> = redis.hget(list(), key).await.map_err(silent)?;
    let Some(text) = text else {
        return Ok(None);
    };
    let grace = read_from(key, &text);
    if grace.is_none() {
        remove(engine, key).await?;
    }
    Ok(grace)
}

/// `false` when it was gone already: of several who end a delay, only one gets `true`.
pub async fn remove(engine: &AEngine, key: &str) -> Result<bool, Failed> {
    let mut redis = opened(engine)?;
    let removed: usize = redis.hdel(list(), key).await.map_err(silent)?;
    Ok(removed > 0)
}

pub async fn all(engine: &AEngine) -> Result<Vec<(String, Grace)>, Failed> {
    let mut redis = opened(engine)?;
    let kept: HashMap<String, String> = redis.hgetall(list()).await.map_err(silent)?;
    let kept = kept.into_iter().filter_map(|(key, text)| {
        let grace = read_from(&key, &text)?;
        Some((key, grace))
    });
    Ok(kept.collect())
}
