//! The tickets. Their author may have left when they are handled.
use runique::prelude::serde_json::{Value, json};

use super::happened::Happened;
use base_writing::sent_values;
use guild_workflows::values::number;

pub async fn created(it: &Happened<'_>) -> Option<Value> {
    Some(json!({
        "member": it.member("userId").await?,
        "channel": it.channel("channelId").await,
        "subject": it.text("subject"),
        "ticketType": it.text("ticketTypeLabel"),
    }))
}

/// In an anonymous ticket, nothing starts at what its author writes: it would name them.
pub async fn message(it: &Happened<'_>) -> Option<Value> {
    let is_from_owner = it.payload["authorId"] == it.payload["userId"];
    let is_anonymous = it.is("anonymous");
    if is_from_owner && is_anonymous {
        return None;
    }
    let member = it.person("authorId").await?;
    let owner = if is_anonymous {
        None
    } else {
        it.member("userId").await
    };
    Some(json!({
        "member": member,
        "owner": owner,
        "channel": it.channel("channelId").await,
        "fromOwner": is_from_owner,
    }))
}

/// Taken, given back or opened again, by who comes out of the port `by`.
pub async fn handled(it: &Happened<'_>, by: &str) -> Value {
    json!({
        "member": it.member_or_departed("userId", "userTag").await,
        by: it.member("actorId").await,
        "channel": it.channel("channelId").await,
        "subject": it.text("subject"),
        "ticketType": it.text("ticketTypeLabel"),
    })
}

pub async fn closed(it: &Happened<'_>) -> Value {
    json!({
        "member": it.member_or_departed("userId", "userTag").await,
        "closedBy": it.member("closedById").await,
        "staff": it.member("claimedById").await,
        "channel": it.channel("channelId").await,
        "subject": it.text("subject"),
        "ticketType": it.text("ticketTypeLabel"),
        "minutes": it.minutes_since("openedAt"),
    })
}

pub async fn rated(it: &Happened<'_>) -> Option<Value> {
    let rating = sent_values::number(it.payload.get("rating"));
    let rating = rating.filter(|rating| rating.fract() == 0.0)?;
    Some(json!({
        "member": it.member_or_departed("userId", "userTag").await,
        "staff": it.member("staffId").await,
        "channel": it.channel("channelId").await,
        "rating": number(rating),
        "subject": it.text("subject"),
        "ticketType": it.text("ticketTypeLabel"),
    }))
}
