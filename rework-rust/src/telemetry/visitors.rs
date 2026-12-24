//! Telling visitors apart without knowing them: a hash of their identifier,
//! whose salt changes every day and lives two days in Redis, shared with the
//! bot. Once it is gone, no hash leads back to a member.
use std::sync::{Mutex, PoisonError};

use redis::{AsyncCommands, ExistenceCheck, RedisResult, SetExpiry, SetOptions};
use runique::prelude::*;

use base::common::{
    database::redis_db,
    security::crypto::{random_text, sha256_hex},
};

const SALT_SECONDS: u64 = 2 * 24 * 60 * 60;

/// The last day asked for, with its salt.
static SALT: Mutex<Option<(String, String)>> = Mutex::new(None);

/// The member's hash for the day `date`; `None` without Redis: their counters
/// are kept, not their visit.
pub async fn hash_of(engine: &AEngine, user_id: &str, date: &str) -> Option<String> {
    let salt = salt_of(engine, date).await?;
    let mut hash = sha256_hex(&format!("{salt}:{user_id}"));
    hash.truncate(32);
    Some(hash)
}

async fn salt_of(engine: &AEngine, date: &str) -> Option<String> {
    let known = SALT.lock().unwrap_or_else(PoisonError::into_inner).clone();
    if let Some((_, salt)) = known.filter(|(day, _)| day == date) {
        return Some(salt);
    }
    let salt = shared_salt(engine, date)
        .await?
        .inspect_err(|error| tracing::warn!(%error, "sel de la télémétrie indisponible"))
        .ok()?;
    // The bot's cache holds JSON.
    let salt: String = serde_json::from_str(&salt).ok()?;
    *SALT.lock().unwrap_or_else(PoisonError::into_inner) = Some((date.to_string(), salt.clone()));
    Some(salt)
}

/// The salt in Redis, made up by the first server to ask for it.
async fn shared_salt(engine: &AEngine, date: &str) -> Option<RedisResult<String>> {
    let mut redis = redis_db::shared_redis(engine)?;
    let key = format!("dash-telemetry:salt:{date}");
    let new = serde_json::json!(random_text::<16>()?).to_string();
    let only_first = SetOptions::default()
        .conditional_set(ExistenceCheck::NX)
        .with_expiration(SetExpiry::EX(SALT_SECONDS));
    let set: RedisResult<Option<String>> = redis.set_options(key.as_str(), new, only_first).await;
    Some(match set {
        Ok(_) => redis.get(key.as_str()).await,
        Err(error) => Err(error),
    })
}
