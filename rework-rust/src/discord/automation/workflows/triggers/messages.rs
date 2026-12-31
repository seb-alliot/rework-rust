//! The messages, their reactions and their buttons.
use runique::prelude::serde_json::{Value, json};

use super::happened::Happened;
use crate::reading;

pub async fn sent(it: &Happened<'_>) -> Option<Value> {
    Some(json!({
        "member": it.member("authorId").await?,
        "channel": it.channel("channelId").await?,
        "message": it.message("content", "authorId"),
    }))
}

/// Not those of bots: they keep changing theirs, counters and panels.
pub async fn edited(it: &Happened<'_>) -> Option<Value> {
    Some(json!({
        "member": it.person("authorId").await?,
        "channel": it.channel("channelId").await?,
        "message": it.message("newContent", "authorId"),
        "oldContent": it.text("oldContent"),
    }))
}

/// Not those of bots either: a warning that erases itself would start it each time.
pub async fn deleted(it: &Happened<'_>) -> Option<Value> {
    Some(json!({
        "member": it.person("authorId").await?,
        "channel": it.channel("channelId").await,
        "content": it.text("content"),
    }))
}

pub async fn pinned(it: &Happened<'_>) -> Option<Value> {
    Some(json!({
        "member": it.person("userId").await?,
        "message": it.message_there().await,
        "channel": it.channel("channelId").await,
    }))
}

pub async fn reaction(it: &Happened<'_>) -> Option<Value> {
    let member = it.member("userId").await?;
    let message = it.message_there().await;
    let author = if message.author_id.is_empty() {
        None
    } else {
        reading::member(it.around, &message.author_id).await
    };
    Some(json!({
        "member": member,
        "channel": it.channel("channelId").await,
        "emoji": it.text("emoji"),
        "message": message,
        "author": author,
    }))
}

pub async fn reactions_counted(it: &Happened<'_>) -> Option<Value> {
    Some(json!({
        "member": it.member("userId").await?,
        "emoji": it.text("emoji"),
        "count": it.number("after"),
        "message": it.message_there().await,
        "channel": it.channel("channelId").await,
    }))
}

pub async fn button(it: &Happened<'_>) -> Option<Value> {
    Some(json!({
        "member": it.member("userId").await?,
        "button": it.text("buttonKey"),
        "label": it.text("buttonLabel"),
        "channel": it.channel("channelId").await,
        "message": it.message_there().await,
    }))
}
