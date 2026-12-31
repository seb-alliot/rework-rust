//! The shop, the bets, the debts, the quests and the drops.
use runique::prelude::serde_json::{Value, json};

use super::happened::Happened;
use crate::reading;
use guild_workflows::{
    graph::catalog::Family,
    values::{as_number, number},
};

/// The member is who receives the offer.
pub async fn purchase(it: &Happened<'_>) -> Option<Value> {
    Some(json!({
        "member": it.member("recipientId").await?,
        "buyer": it.member("buyerId").await,
        "offer": it.text("offerName"),
        "price": it.number("price"),
        "isGift": it.payload["buyerId"] != it.payload["recipientId"],
    }))
}

pub async fn order_refused(it: &Happened<'_>) -> Option<Value> {
    Some(json!({
        "member": it.member("recipientId").await?,
        "staff": it.member("staffId").await,
        "offer": it.text("offerName"),
        "price": it.number("price"),
        "reason": it.text("reason"),
    }))
}

/// Several may win, the actions speak to one: the first, the others being only counted.
pub async fn bet_won(it: &Happened<'_>) -> Option<Value> {
    let winners = it.payload["winners"].as_array()?;
    let first = winners.first()?;
    Some(json!({
        "member": reading::member(it.around, first["userId"].as_str()?).await?,
        "subject": it.text("subject"),
        "side": it.text("winningSideLabel"),
        "netGain": number(as_number(&first["netGain"])),
        "pot": it.number("pot"),
        "winnerCount": winners.len(),
    }))
}

/// Many are given their stake back at once: the event is about none of them.
pub fn bet_refunded(it: &Happened<'_>) -> Value {
    let refunded = it.payload["refunded"].as_array().into_iter().flatten();
    let refunded: f64 = refunded.map(|one| as_number(&one["amount"])).sum();
    json!({
        "subject": it.text("subject"),
        "reason": it.text("reason"),
        "refunded": number(refunded),
    })
}

pub async fn debt_opened(it: &Happened<'_>) -> Option<Value> {
    Some(json!({
        "member": it.member("userId").await?,
        "amount": it.number("amount"),
        "total": it.number("total"),
    }))
}

pub async fn debt_cleared(it: &Happened<'_>) -> Option<Value> {
    Some(json!({
        "member": it.member("userId").await?,
        "repaid": it.number("repaid"),
    }))
}

pub async fn quest(it: &Happened<'_>) -> Option<Value> {
    Some(json!({
        "member": it.member("userId").await?,
        "quest": it.text("name"),
        "coins": it.number("coins"),
        "xp": it.number("xp"),
    }))
}

pub async fn drop_claimed(it: &Happened<'_>) -> Option<Value> {
    Some(json!({
        "member": it.member("userId").await?,
        "reward": it.label(Family::DropReward, "dropType"),
        "amount": it.number("amount"),
        "channel": it.channel("channelId").await,
    }))
}
