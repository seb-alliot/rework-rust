//! What this server tells the TypeScript bot, or asks it, on
//! `/api/internal/*`. Each call is a function of one of these modules: nobody
//! else writes an `/api/internal/` address. A module empties as the bot is
//! ported.
pub mod after_write;
pub mod analytics;
pub mod business_events;
pub mod custom_statuses;
pub mod leveling;
pub mod live_updates;
pub mod logs;
pub mod memory;
pub mod notifications;
pub mod scam_dataset;
pub mod tag_automod;
pub mod temp_voice;
pub mod voice_intents;
pub mod welcome;
pub mod workflows;

use reqwest::Client;
use runique::prelude::{Duration, LazyLock, Serialize};
use serde::de::DeserializeOwned;

use crate::{presence, relay::BOT_API_PORT};
use base_security::crypto::sha256_hex;
use base_settings::SETTINGS;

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
async fn send_to_bot_and_wait<B: Serialize + ?Sized>(
    path: &str,
    body: &B,
    wait: Duration,
) -> Result<reqwest::Response, String> {
    let Some(secret) = SECRET.as_deref() else {
        return Err("no JWT_SECRET shared with the bot".to_string());
    };
    let sent = HTTP
        .post(format!(
            "http://127.0.0.1:{BOT_API_PORT}/api/internal/{path}"
        ))
        .header(SECRET_HEADER, secret)
        .timeout(wait)
        .json(body)
        .send()
        .await;
    if sent.as_ref().is_err_and(reqwest::Error::is_connect) {
        presence::check_silence().await;
    }
    let answer = sent.map_err(|error| error.to_string())?;
    if answer.status().is_success() {
        Ok(answer)
    } else {
        Err(format!("the bot answered {}", answer.status()))
    }
}

/// The same for a question: what the bot answers, read as `T`.
async fn ask<T: DeserializeOwned, B: Serialize + ?Sized>(
    path: &str,
    body: &B,
    wait: Duration,
) -> Result<T, String> {
    let answer = send_to_bot_and_wait(path, body, wait).await?;
    answer.json().await.map_err(|error| error.to_string())
}
