//! The Redis shared with the bot, registered with `with_custom_db`.
use std::time::Duration;

use redis::{
    Client,
    aio::{ConnectionManager, ConnectionManagerConfig},
};
use reqwest::Url;
use runique::prelude::AEngine;

use crate::settings::text;

/// Longest wait for a connection, then for an answer.
const TIMEOUT: Duration = Duration::from_secs(3);

/// The connection of `REDIS_URL`, or of `REDIS_HOST`, `REDIS_PORT` and
/// `REDIS_PASSWORD`; `None` when neither is set. Opened by the first command
/// and again after a cut: a Redis started late is found.
pub fn connect_redis() -> Result<Option<ConnectionManager>, Box<dyn std::error::Error>> {
    if text("REDIS_CLUSTER_NODES").is_some() {
        return Err("REDIS_CLUSTER_NODES : le mode cluster n'est pas encore géré en Rust".into());
    }
    let Some(url) = redis_url()? else {
        return Ok(None);
    };
    let config = ConnectionManagerConfig::new()
        .set_connection_timeout(Some(TIMEOUT))
        .set_response_timeout(Some(TIMEOUT));
    let redis = ConnectionManager::new_lazy_with_config(Client::open(url)?, config)?;
    Ok(Some(redis))
}

fn redis_url() -> Result<Option<String>, Box<dyn std::error::Error>> {
    if let Some(url) = text("REDIS_URL") {
        return Ok(Some(url));
    }
    let Some(host) = text("REDIS_HOST") else {
        return Ok(None);
    };
    let port = text("REDIS_PORT").unwrap_or_else(|| "6379".to_string());
    let mut url = Url::parse(&format!("redis://{host}:{port}"))?;
    if let Some(password) = text("REDIS_PASSWORD") {
        url.set_password(Some(&password))
            .map_err(|()| "REDIS_PASSWORD ne peut pas être utilisé avec REDIS_HOST")?;
    }
    Ok(Some(url.into()))
}

/// The connection given to `with_custom_db`; a clone shares it.
pub fn shared_redis(engine: &AEngine) -> Option<ConnectionManager> {
    engine
        .extension::<ConnectionManager>()
        .map(|redis| (*redis).clone())
}
