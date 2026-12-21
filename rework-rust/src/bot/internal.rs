//! What this server asks the bot itself, on `/api/internal/*`: what only its
//! process can do. The bot answers nobody else there, and writes nothing this
//! server could: only what it learns or copies from Discord.
use reqwest::Client;
use runique::prelude::{Duration, LazyLock, StatusCode, serde_json::Value};
use serde::de::DeserializeOwned;

use super::relay::BOT_API_PORT;
use crate::{common::crypto::sha256_hex, settings::SETTINGS};

/// Proves to the bot that the request comes from here.
const SECRET_HEADER: &str = "x-kotbo-internal-secret";

static HTTP: LazyLock<Client> = LazyLock::new(|| {
    Client::builder()
        .no_proxy()
        .build()
        .expect("the HTTP client can be built")
});

/// What both sides can compute and nobody else: never the secret itself.
static SECRET: LazyLock<Option<String>> = LazyLock::new(|| {
    let secret = SETTINGS.jwt_secret.as_str();
    (!secret.is_empty()).then(|| sha256_hex(&format!("kotbo-internal:{secret}")))
});

/// Sends `body` to the bot's `/api/internal/{path}` and waits for it at most
/// `wait`. The error says why it didn't answer as expected.
pub async fn tell(path: &str, body: &Value, wait: Duration) -> Result<reqwest::Response, String> {
    let Some(secret) = SECRET.as_deref() else {
        return Err("no JWT_SECRET shared with the bot".to_string());
    };
    let answer = HTTP
        .post(format!(
            "http://127.0.0.1:{BOT_API_PORT}/api/internal/{path}"
        ))
        .header(SECRET_HEADER, secret)
        .timeout(wait)
        .json(body)
        .send()
        .await
        .map_err(|error| error.to_string())?;
    if answer.status().is_success() {
        Ok(answer)
    } else {
        Err(format!("the bot answered {}", answer.status()))
    }
}

/// The same for a question: what the bot answers, read as `T`.
pub async fn ask<T: DeserializeOwned>(
    path: &str,
    body: &Value,
    wait: Duration,
) -> Result<T, String> {
    let answer = tell(path, body, wait).await?;
    answer.json().await.map_err(|error| error.to_string())
}

/// `/api/internal/*` is for this server only. A browser asking for one is told
/// there is nothing, instead of being relayed.
pub async fn closed_to_browsers() -> StatusCode {
    StatusCode::NOT_FOUND
}
