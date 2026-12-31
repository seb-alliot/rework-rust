//! A message sent once to an address a server chose, without a signature nor a trace: the
//! announcement of an absence, for one.
use reqwest::{RequestBuilder, StatusCode};
use runique::{
    prelude::serde_json::Value,
    tokio::time::{Duration, Instant, timeout_at},
};

use super::attempt::{HTTP, PATIENCE, undelivered};
use crate::{address, failure_texts::kept};

/// Posts `body` at `address`, checked as the one of a webhook is. The error is for the
/// logs.
pub async fn post_plain(address: &str, body: &Value) -> Result<(), String> {
    let url = address::checked(address).map_err(|_| kept("api.webhook_failed_address"))?;
    let status = send(HTTP.post(url).json(body), PATIENCE).await?;
    if status.is_success() {
        Ok(())
    } else {
        Err(status.to_string())
    }
}

/// Puts `body` at `address` with the same care, for the storage a server chose. Gives the
/// status of the answer.
pub async fn put_plain(
    address: &str,
    headers: &[(&str, String)],
    body: String,
    patience: Duration,
) -> Result<StatusCode, String> {
    let url = address::checked(address).map_err(|_| kept("api.webhook_failed_address"))?;
    let mut request = HTTP.put(url).body(body);
    for (name, value) in headers {
        request = request.header(*name, value);
    }
    send(request, patience).await
}

async fn send(request: RequestBuilder, patience: Duration) -> Result<StatusCode, String> {
    match timeout_at(Instant::now() + patience, request.send()).await {
        Ok(Ok(answer)) => Ok(answer.status()),
        Ok(Err(error)) => Err(undelivered(&error).why),
        Err(elapsed) => Err(elapsed.to_string()),
    }
}
