//! The voice channels.
use runique::prelude::serde_json::{Value, json};

use super::happened::Happened;

/// Also for a temporary channel its member just opened.
pub async fn joined(it: &Happened<'_>) -> Option<Value> {
    Some(json!({
        "member": it.member("userId").await?,
        "channel": it.channel("channelId").await,
    }))
}

pub async fn left(it: &Happened<'_>) -> Option<Value> {
    Some(json!({
        "member": it.member("userId").await?,
        "channel": it.channel("channelId").await,
        "minutes": it.minutes_in("durationMs"),
    }))
}

pub async fn moved(it: &Happened<'_>) -> Option<Value> {
    Some(json!({
        "member": it.member("userId").await?,
        "channel": it.channel("toChannelId").await,
        "fromChannel": it.channel("fromChannelId").await,
        "minutes": it.minutes_since("joinTimestamp"),
    }))
}
