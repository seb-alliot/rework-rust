//! Asking Discord, at its pace.
use std::{sync::LazyLock, time::Duration};

use reqwest::{Client, Method, RequestBuilder, Response};
use runique::{
    axum::http::{StatusCode, header::RETRY_AFTER},
    prelude::Serialize,
    serde::de::DeserializeOwned,
    tokio::time::sleep,
};

use crate::DiscordError;
use base_settings::SETTINGS;

const API: &str = "https://discord.com/api/v10";

/// How long Discord may make us wait, and how many times.
struct Patience {
    retries: u32,
    longest: f64,
}

/// Someone waits for the answer.
const READING: Patience = Patience {
    retries: 2,
    longest: 3.0,
};

/// Giving up would leave a server half changed.
const CHANGING: Patience = Patience {
    retries: 5,
    longest: 60.0,
};

pub static HTTP: LazyLock<Client> = LazyLock::new(|| {
    Client::builder()
        .timeout(Duration::from_secs(8))
        .build()
        .expect("the HTTP client can be built")
});

static BOT_AUTHORIZATION: LazyLock<String> =
    LazyLock::new(|| format!("Bot {}", SETTINGS.discord_token));

/// What Discord tells the holder of `authorization` at `path`.
pub async fn get<T: DeserializeOwned>(path: &str, authorization: &str) -> Result<T, DiscordError> {
    let request = HTTP.get(format!("{API}{path}"));
    read(send(request, authorization, READING).await?).await
}

/// What Discord tells the bot at `path`.
pub async fn as_bot<T: DeserializeOwned>(path: &str) -> Result<T, DiscordError> {
    get(path, &BOT_AUTHORIZATION).await
}

/// Changes something on Discord as the bot. The server's own journal keeps the
/// `reason`.
pub async fn change<B: Serialize + ?Sized>(
    method: Method,
    path: &str,
    body: &B,
    reason: &str,
) -> Result<Response, DiscordError> {
    let request = HTTP
        .request(method, format!("{API}{path}"))
        .header("x-audit-log-reason", urlencoding::encode(reason).as_ref())
        .json(body);
    accepted(send(request, &BOT_AUTHORIZATION, CHANGING).await?)
}

/// Removes something from Discord as the bot, with the `reason` for the server's
/// journal.
pub async fn remove(path: &str, reason: &str) -> Result<(), DiscordError> {
    let request = HTTP
        .delete(format!("{API}{path}"))
        .header("x-audit-log-reason", urlencoding::encode(reason).as_ref());
    accepted(send(request, &BOT_AUTHORIZATION, CHANGING).await?)?;
    Ok(())
}

pub fn bot_authorization() -> String {
    BOT_AUTHORIZATION.clone()
}

/// The JSON Discord answered with.
pub async fn read<T: DeserializeOwned>(response: Response) -> Result<T, DiscordError> {
    Ok(accepted(response)?.json().await?)
}

fn accepted(response: Response) -> Result<Response, DiscordError> {
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }
    // 429: too many requests, which is no answer about this one.
    if status.is_client_error() && status.as_u16() != 429 {
        Err(DiscordError::Refused(status.as_u16()))
    } else {
        Err(DiscordError::Unavailable(status.to_string()))
    }
}

/// Sends a request, again when Discord asks to slow down.
async fn send(
    request: RequestBuilder,
    authorization: &str,
    patience: Patience,
) -> Result<Response, DiscordError> {
    let request = request.header("authorization", authorization);
    let mut retries = 0;
    loop {
        let attempt = request
            .try_clone()
            .ok_or_else(|| DiscordError::Unavailable("requête non répétable".to_string()))?;
        let response = attempt.send().await?;
        if response.status() != StatusCode::TOO_MANY_REQUESTS || retries == patience.retries {
            return Ok(response);
        }
        retries += 1;
        let seconds = response
            .headers()
            .get(RETRY_AFTER)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.parse::<f64>().ok())
            .filter(|seconds| seconds.is_finite())
            .unwrap_or(1.0);
        sleep(Duration::from_secs_f64(
            seconds.clamp(0.5, patience.longest),
        ))
        .await;
    }
}
