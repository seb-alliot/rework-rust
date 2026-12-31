//! Who arrives, leaves or changes, and how far a member got.
use runique::prelude::serde_json::{Value, json};

use super::happened::{Happened, departed};
use guild_workflows::values::{as_bool, as_number, number};

pub async fn alone(it: &Happened<'_>) -> Option<Value> {
    Some(json!({ "member": it.member("userId").await? }))
}

/// Discord says nothing any more of who left.
pub async fn left(it: &Happened<'_>) -> Option<Value> {
    let member = it.member("userId").await.unwrap_or_else(|| {
        let is_bot = as_bool(&it.payload["isBot"]);
        departed(it.text("userId"), it.text("userTag"), is_bot)
    });
    Some(json!({ "member": member }))
}

pub async fn invited(it: &Happened<'_>) -> Option<Value> {
    Some(json!({
        "member": it.member("userId").await?,
        "inviter": it.member("inviterId").await,
        "inviteCode": it.text("inviteCode"),
    }))
}

pub async fn after_days(it: &Happened<'_>) -> Option<Value> {
    Some(json!({
        "member": it.member("userId").await?,
        "days": it.number("days"),
    }))
}

pub async fn boost(it: &Happened<'_>) -> Option<Value> {
    Some(json!({
        "member": it.member("userId").await?,
        "boostCount": it.around.server.boost_count.unwrap_or_default(),
    }))
}

pub async fn timed_out(it: &Happened<'_>) -> Option<Value> {
    Some(json!({
        "member": it.member("userId").await?,
        "minutes": it.minutes_until("until"),
    }))
}

pub async fn renamed(it: &Happened<'_>) -> Option<Value> {
    Some(json!({
        "member": it.member("userId").await?,
        "oldNickname": it.text("oldNickname"),
        "newNickname": it.text("newNickname"),
    }))
}

pub async fn tag_changed(it: &Happened<'_>) -> Option<Value> {
    // The one they left, when they wear none any more.
    let of_server = if it.payload["newGuildId"].is_null() {
        "oldGuildId"
    } else {
        "newGuildId"
    };
    Some(json!({
        "member": it.member("userId").await?,
        "newTag": it.text("newTag"),
        "oldTag": it.text("oldTag"),
        "serverId": it.text(of_server),
        "isOwnGuild": as_bool(&it.payload["isOwnGuild"]),
    }))
}

pub async fn role_changed(it: &Happened<'_>) -> Option<Value> {
    Some(json!({
        "member": it.member("userId").await?,
        "role": it.role("roleId").await?,
    }))
}

/// The total just reached: that it passes the number asked for was seen to before.
fn reached(it: &Happened<'_>) -> Value {
    number(as_number(&it.payload["after"]).floor())
}

pub async fn messages_counted(it: &Happened<'_>) -> Option<Value> {
    Some(json!({
        "member": it.person("userId").await?,
        "messages": reached(it),
    }))
}

pub async fn voice_counted(it: &Happened<'_>) -> Option<Value> {
    Some(json!({
        "member": it.person("userId").await?,
        "hours": reached(it),
    }))
}

pub async fn level_up(it: &Happened<'_>) -> Option<Value> {
    Some(json!({
        "member": it.member("userId").await?,
        "level": it.number("level"),
    }))
}
