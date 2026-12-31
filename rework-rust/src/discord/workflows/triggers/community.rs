//! The forms, the suggestions, the starboard, the confessions, the thanks and the streams.
use runique::prelude::serde_json::{Value, json};

use super::happened::Happened;
use guild_workflows::{
    graph::catalog::{Family, label_of},
    values::as_text,
};

pub async fn form(it: &Happened<'_>) -> Value {
    let answers = it.payload["answers"].as_array();
    let answers = answers.into_iter().flatten().map(|answer| {
        let (asked, given) = (as_text(&answer["label"]), as_text(&answer["value"]));
        format!("{asked} : {given}")
    });
    let answers: Vec<String> = answers.collect();
    json!({
        "member": it.member("userId").await,
        "formName": it.text("formName"),
        "answers": answers.join("\n"),
        "authorName": it.text("authorName"),
    })
}

pub async fn suggestion(it: &Happened<'_>) -> Option<Value> {
    Some(json!({
        "member": it.member("userId").await?,
        "content": it.text("content"),
        "title": it.text("title"),
        "category": it.text("category"),
        "channel": it.channel("channelId").await,
        "message": it.message_of_bot().await,
    }))
}

pub async fn suggestion_voted(it: &Happened<'_>) -> Value {
    json!({
        "member": it.member_or_departed("userId", "username").await,
        "content": it.text("content"),
        "title": it.text("title"),
        "category": it.text("category"),
        "upvotes": it.number("upvotes"),
        "downvotes": it.number("downvotes"),
        "threshold": it.number("threshold"),
        "message": it.message_of_bot().await,
    })
}

pub async fn suggestion_resolved(it: &Happened<'_>) -> Value {
    let status = it.text("status");
    let before = if it.payload["previousStatus"].is_null() {
        "PENDING".to_string()
    } else {
        it.text("previousStatus")
    };
    json!({
        "member": it.member_or_departed("userId", "username").await,
        "staff": it.member("respondedById").await,
        "content": it.text("content"),
        "title": it.text("title"),
        "category": it.text("category"),
        "response": it.text("responseText"),
        "statusLabel": label_of(Family::SuggestionStatus, &status),
        "previousStatusLabel": label_of(Family::SuggestionStatus, &before),
        "upvotes": it.number("upvotes"),
        "downvotes": it.number("downvotes"),
        "isApproved": status == "APPROVED",
        "isInProgress": status == "IN_PROGRESS",
        "isRejected": status == "REJECTED",
        "isImplemented": status == "IMPLEMENTED",
    })
}

/// The address of a message of the server, whose channel and identifier are under these keys.
fn address(it: &Happened<'_>, channel_key: &str, message_key: &str) -> String {
    let (channel_id, message_id) = (it.text(channel_key), it.text(message_key));
    let here = it.around.here;
    format!("https://discord.com/channels/{here}/{channel_id}/{message_id}")
}

/// Its author may have left: the message is worth telling of all the same.
pub async fn starred(it: &Happened<'_>) -> Value {
    json!({
        "member": it.member_or_departed("authorId", "authorId").await,
        "channel": it.channel("channelId").await,
        "score": it.number("score"),
        "featuredCount": it.number("featuredCount"),
        "messageUrl": address(it, "channelId", "messageId"),
        "starMessageUrl": address(it, "starChannelId", "starMessageId"),
    })
}

pub async fn unstarred(it: &Happened<'_>) -> Value {
    json!({
        "member": it.member_or_departed("authorId", "authorId").await,
        "channel": it.channel("channelId").await,
        "score": it.number("score"),
        "reason": it.label(Family::StarboardRemoval, "reason"),
        "isStaffRemoval": it.payload["reason"] == "STAFF",
    })
}

pub async fn confession(it: &Happened<'_>) -> Value {
    json!({
        "number": it.number("number"),
        "content": it.text("content"),
        "channel": it.channel("channelId").await,
        "message": it.message_there().await,
    })
}

/// The same thanks seen from either side: the trigger is about the first, `giver` or
/// `receiver`. One of them gone, whatever names them would name nobody.
pub async fn reputation(it: &Happened<'_>, [about, other]: [&str; 2]) -> Option<Value> {
    Some(json!({
        "member": it.member(&format!("{about}Id")).await?,
        other: it.member(&format!("{other}Id")).await?,
        "channel": it.channel("channelId").await,
        "reason": it.text("reason"),
        "reputation": it.number("total"),
    }))
}

pub async fn reputation_counted(it: &Happened<'_>) -> Option<Value> {
    Some(json!({
        "member": it.member("receiverId").await?,
        "total": it.number("after"),
    }))
}

pub fn stream_started(it: &Happened<'_>) -> Value {
    json!({
        "streamer": it.text("streamerName"),
        "title": it.text("title"),
        "game": it.text("game"),
        "link": it.text("url"),
    })
}

pub fn stream_ended(it: &Happened<'_>) -> Value {
    json!({
        "streamer": it.text("streamerName"),
        "title": it.text("title"),
        "minutes": it.number("minutes"),
        "link": it.text("url"),
    })
}
