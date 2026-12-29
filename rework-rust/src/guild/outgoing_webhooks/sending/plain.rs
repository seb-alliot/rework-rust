//! A message sent once to an address a server chose, without a signature nor a trace: the
//! announcement of an absence, for one.
use runique::{
    prelude::serde_json::Value,
    tokio::time::{Instant, timeout_at},
};

use super::attempt::{HTTP, PATIENCE, undelivered};
use crate::{address, failure_texts::kept};

/// Posts `body` at `address`, checked as the one of a webhook is. The error is for the
/// logs.
pub async fn post_plain(address: &str, body: &Value) -> Result<(), String> {
    let url = address::checked(address).map_err(|_| kept("api.webhook_failed_address"))?;
    let sent = HTTP.post(url).json(body).send();
    match timeout_at(Instant::now() + PATIENCE, sent).await {
        Ok(Ok(answer)) if answer.status().is_success() => Ok(()),
        Ok(Ok(answer)) => Err(answer.status().to_string()),
        Ok(Err(error)) => Err(undelivered(&error).why),
        Err(elapsed) => Err(elapsed.to_string()),
    }
}
