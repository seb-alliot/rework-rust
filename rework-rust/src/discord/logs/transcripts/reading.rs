//! The messages of a channel, as Discord describes them.
use runique::{chrono::NaiveDateTime, prelude::serde_json::Value};

use base_discord::{DiscordError, requests::api::as_bot};

const PAGE: usize = 100;
/// Discord counts its identifiers from there.
const DISCORD_STARTED_MS: i64 = 1_420_070_400_000;

/// The first identifier Discord could give at this moment.
pub fn id_at(moment: NaiveDateTime) -> u64 {
    let since = moment.and_utc().timestamp_millis() - DISCORD_STARTED_MS;
    u64::try_from(since).unwrap_or(0) << 22
}

/// Whether the message `id` is still in the channel.
pub async fn is_there(channel_id: &str, id: u64) -> Result<bool, DiscordError> {
    match as_bot::<Value>(&format!("/channels/{channel_id}/messages/{id}")).await {
        Ok(_) => Ok(true),
        Err(DiscordError::Refused(_)) => Ok(false),
        Err(error) => Err(error),
    }
}

/// The messages from `first` on, the oldest first: up to `last`, and `most` at the most.
pub async fn from(
    channel_id: &str,
    first: u64,
    last: Option<u64>,
    most: Option<usize>,
) -> Result<Vec<Value>, DiscordError> {
    let mut messages: Vec<Value> = Vec::new();
    let mut after = first.saturating_sub(1);
    loop {
        let wanted = most.map_or(PAGE, |most| PAGE.min(most - messages.len()));
        let mut page = page(channel_id, wanted, &format!("&after={after}")).await?;
        let is_last = page.len() < wanted;
        page.sort_by_key(id_of);
        after = page.last().map_or(after, id_of);
        messages.extend(page);
        if let Some(last) = last
            && after >= last
        {
            messages.retain(|message| id_of(message) <= last);
            return Ok(messages);
        }
        if is_last || most.is_some_and(|most| messages.len() >= most) {
            return Ok(messages);
        }
    }
}

/// The `most` messages up to `last`, or the latest ones, the oldest first.
pub async fn up_to(
    channel_id: &str,
    last: Option<u64>,
    most: usize,
) -> Result<Vec<Value>, DiscordError> {
    let mut messages: Vec<Value> = Vec::new();
    let mut before = last.map(|last| last.saturating_add(1));
    while messages.len() < most {
        let wanted = PAGE.min(most - messages.len());
        let start = before.map_or_else(String::new, |before| format!("&before={before}"));
        let page = page(channel_id, wanted, &start).await?;
        let is_last = page.len() < wanted;
        messages.extend(page);
        before = messages.iter().map(id_of).min();
        if is_last {
            break;
        }
    }
    messages.sort_by_key(id_of);
    Ok(messages)
}

async fn page(channel_id: &str, most: usize, start: &str) -> Result<Vec<Value>, DiscordError> {
    as_bot(&format!(
        "/channels/{channel_id}/messages?limit={most}{start}"
    ))
    .await
}

fn id_of(message: &Value) -> u64 {
    let id = message["id"].as_str().and_then(|id| id.parse().ok());
    id.unwrap_or_default()
}
