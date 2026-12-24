//! `/health/*`: whether this server's own database and Redis answer.
mod routes;

use std::{fmt::Display, time::Instant};

use runique::prelude::*;

use base::common::database::redis_db;

pub use routes::routes;

/// Longest wait for a component in a health check, as in the bot.
const HEALTH_TIMEOUT: Duration = Duration::from_secs(3);

/// `/health/db`: this server's own database, not the bot's.
pub async fn health_db(Extension(engine): Extension<AEngine>) -> Response {
    health("database", engine.db.ping()).await
}

/// `/health/redis`: the one the dashboard's sessions are in.
pub async fn health_redis(Extension(engine): Extension<AEngine>) -> Response {
    let Some(mut redis) = redis_db::shared_redis(&engine) else {
        return unhealthy("redis", None, "Redis non initialisé".to_string());
    };
    health("redis", async move {
        redis::cmd("PING").query_async::<()>(&mut redis).await
    })
    .await
}

/// Answers for `component`, up when `ping` succeeds in time.
async fn health<E: Display>(
    component: &str,
    ping: impl Future<Output = std::result::Result<(), E>>,
) -> Response {
    let start = Instant::now();
    let ping = tokio::time::timeout(HEALTH_TIMEOUT, ping).await;
    let latency_ms = u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX);

    let error = match ping {
        Ok(Ok(())) => {
            return Json(serde_json::json!({
                "ok": true,
                "component": component,
                "status": "up",
                "latencyMs": latency_ms,
            }))
            .into_response();
        }
        Ok(Err(error)) => error.to_string(),
        Err(_) => format!("Timeout après {}ms", HEALTH_TIMEOUT.as_millis()),
    };
    // Public route: the cause names the host, shown in debug only.
    let error = if is_debug() {
        error
    } else {
        "Indisponible".to_string()
    };
    unhealthy(component, Some(latency_ms), error)
}

fn unhealthy(component: &str, latency_ms: Option<u64>, error: String) -> Response {
    let mut body = serde_json::json!({
        "ok": false,
        "component": component,
        "status": "down",
        "error": error,
    });
    if let Some(latency_ms) = latency_ms {
        body["latencyMs"] = latency_ms.into();
    }
    (StatusCode::SERVICE_UNAVAILABLE, Json(body)).into_response()
}
