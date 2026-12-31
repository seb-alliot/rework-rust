//! The giveaways, the lotteries, the seasons, the tournaments and the events. Where someone
//! wins, nothing starts without them: every action would speak to nobody.
use runique::prelude::serde_json::{Value, json};

use super::happened::Happened;
use guild_workflows::values::as_text;

pub async fn giveaway_entry(it: &Happened<'_>) -> Option<Value> {
    Some(json!({
        "member": it.member("userId").await?,
        "prize": it.text("prize"),
        "participants": it.number("participantCount"),
    }))
}

pub async fn giveaway_winner(it: &Happened<'_>) -> Option<Value> {
    Some(json!({
        "member": it.member("userId").await?,
        "prize": it.text("prize"),
    }))
}

pub fn giveaway_ended(it: &Happened<'_>) -> Value {
    json!({
        "prize": it.text("prize"),
        "participants": it.number("participantCount"),
        "winners": it.number("winnerCount"),
    })
}

pub async fn lottery_tickets(it: &Happened<'_>) -> Option<Value> {
    Some(json!({
        "member": it.member("userId").await?,
        "lottery": it.text("title"),
        "tickets": it.number("tickets"),
        "held": it.number("held"),
        "total": it.number("total"),
    }))
}

pub async fn lottery_winner(it: &Happened<'_>) -> Option<Value> {
    Some(json!({
        "member": it.member("userId").await?,
        "lottery": it.text("title"),
        "rank": it.number("rank"),
        "prize": it.text("prize"),
    }))
}

pub fn season_started(it: &Happened<'_>) -> Value {
    json!({
        "season": it.text("name"),
        "number": it.number("number"),
    })
}

pub async fn season_ended(it: &Happened<'_>) -> Option<Value> {
    Some(json!({
        "member": it.member("winnerId").await?,
        "season": it.text("name"),
        "number": it.number("number"),
        "participants": it.number("participants"),
        "winnerXp": it.number("winnerXp"),
    }))
}

pub fn tournament_started(it: &Happened<'_>) -> Value {
    json!({
        "tournament": it.text("title"),
        "participants": it.number("participantCount"),
        "link": it.text("url"),
    })
}

pub async fn tournament_match(it: &Happened<'_>) -> Option<Value> {
    let opponents = &it.payload["opponentNames"];
    let opponents = if opponents.is_array() {
        as_text(opponents)
    } else {
        String::new()
    };
    Some(json!({
        "member": it.member("winnerUserId").await?,
        "tournament": it.text("title"),
        "match": it.number("matchNumber"),
        "opponents": opponents,
        "score": it.text("score"),
        "link": it.text("url"),
    }))
}

pub async fn tournament_finished(it: &Happened<'_>) -> Option<Value> {
    Some(json!({
        "member": it.member("championUserId").await?,
        "tournament": it.text("title"),
        "participants": it.number("participantCount"),
        "link": it.text("url"),
    }))
}

pub async fn registered(it: &Happened<'_>) -> Option<Value> {
    Some(json!({
        "member": it.member("userId").await?,
        "event": it.text("title"),
        "registrations": it.number("registrations"),
        "maxEntries": it.number("maxEntries"),
    }))
}

pub async fn published(it: &Happened<'_>) -> Value {
    json!({
        "event": it.text("title"),
        "channel": it.channel("channelId").await,
    })
}
