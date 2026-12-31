//! The channels, the threads, the roles and the invitations of the server.
use runique::prelude::{
    HashMap,
    serde_json::{Value, json},
    tracing,
};

use super::happened::Happened;
use base_discord::server_content::server::{Channel, kind};
use base_writing::format::rounded;
use guild_channels::threads::thread_panels::on_discord;
use guild_workflows::{
    graph::catalog::Family,
    values::{ChannelValue, RoleValue, as_number, number},
};

pub async fn channel_made(it: &Happened<'_>) -> Option<Value> {
    match it.channel("channelId").await {
        Some(channel) => Some(json!({ "channel": channel })),
        None => channel_gone(it),
    }
}

/// Only what the event says of it is left.
pub fn channel_gone(it: &Happened<'_>) -> Option<Value> {
    let channel = ChannelValue {
        id: it.payload["channelId"].as_str()?.to_string(),
        name: it.text("channelName"),
        category_name: None,
    };
    Some(json!({ "channel": channel }))
}

pub async fn role_made(it: &Happened<'_>) -> Option<Value> {
    match it.role("roleId").await {
        Some(role) => Some(json!({ "role": role })),
        None => role_gone(it),
    }
}

pub fn role_gone(it: &Happened<'_>) -> Option<Value> {
    let role = RoleValue {
        id: it.payload["roleId"].as_str()?.to_string(),
        name: it.text("roleName"),
    };
    Some(json!({ "role": role }))
}

/// Not one a bot opens: the action that opens a thread would start it again.
pub async fn thread_made(it: &Happened<'_>) -> Option<Value> {
    let member = it.person("creatorId").await?;
    let thread = it.channel("threadId").await?;
    let tags = tags_of_post(it, &thread.id).await;
    Some(json!({
        "thread": thread,
        "member": member,
        "channel": it.channel("channelId").await,
        "isForumPost": tags.is_some(),
        "tags": tags.unwrap_or_default(),
    }))
}

/// The names of the tags chosen for a forum post, `None` for any other thread.
async fn tags_of_post(it: &Happened<'_>, thread_id: &str) -> Option<String> {
    let server = it.around.server;
    let known = server.channel(thread_id).and_then(Channel::parent_id);
    let parent_id = known.or_else(|| it.payload["channelId"].as_str())?;
    let forum = server.channel(parent_id)?;
    if forum.kind != kind::FORUM {
        return None;
    }
    let post = on_discord::read(thread_id).await;
    let post = post.inspect_err(|error| tracing::warn!(%error, thread_id, "tags illisibles"));
    let post = post.ok().flatten();
    let chosen = post.map(|post| post.applied_tags).unwrap_or_default();
    let offered = forum.available_tags.iter();
    let names: HashMap<_, _> = offered
        .map(|tag| (tag.id.as_str(), tag.name.as_str()))
        .collect();
    let names: Vec<&str> = chosen
        .iter()
        .filter_map(|id| names.get(id.as_str()).copied())
        .filter(|name| !name.is_empty())
        .collect();
    Some(names.join(", "))
}

pub async fn invitation_made(it: &Happened<'_>) -> Option<Value> {
    const HOUR: f64 = 3600.0;

    let lasts = as_number(&it.payload["maxAge"]);
    Some(json!({
        "member": it.person("inviterId").await?,
        "inviteCode": it.text("code"),
        "channel": it.channel("channelId").await,
        "maxUses": it.number("maxUses"),
        "hours": number(rounded(lasts / HOUR)),
    }))
}

pub async fn health(it: &Happened<'_>) -> Option<Value> {
    Some(json!({
        "channel": it.channel("channelId").await?,
        "status": it.label(Family::ChannelHealth, "status"),
        "reason": it.text("reason"),
        "messagesPerDay": it.number("messagesPerDay"),
        "applied": it.is("applied"),
    }))
}
