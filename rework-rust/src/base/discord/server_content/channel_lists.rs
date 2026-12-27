//! The channels of a server to pick from, by what they are for.
use runique::prelude::serde_json::{Value, json};

use super::server::{Channel, Server, kind};
use base_writing::format::name_sort_key;

/// Those the bot may write in, with their kind and their category.
pub fn writable(server: &Server) -> Vec<Value> {
    sorted(server, is_writable)
        .map(|channel| {
            let mut item = channel_as_json(channel);
            item["type"] = kind_name(channel.kind).into();
            item["parentId"] = channel.parent_id().into();
            item
        })
        .collect()
}

pub fn voice(server: &Server) -> Vec<Value> {
    sorted(server, |kind| matches!(kind, kind::VOICE | kind::STAGE))
        .map(|channel| {
            let mut item = channel_as_json(channel);
            item["parentId"] = channel.parent_id().into();
            item
        })
        .collect()
}

pub fn categories(server: &Server) -> Vec<Value> {
    sorted(server, |kind| kind == kind::CATEGORY)
        .map(channel_as_json)
        .collect()
}

/// The channels of the kinds `wanted`, in the order Discord shows them.
fn sorted(server: &Server, wanted: fn(u8) -> bool) -> impl Iterator<Item = &Channel> {
    let mut channels: Vec<&Channel> = server
        .channels
        .iter()
        .filter(|channel| wanted(channel.kind))
        .collect();
    channels.sort_by_cached_key(|channel| (channel.position, name_sort_key(&channel.name)));
    channels.into_iter()
}

fn channel_as_json(channel: &Channel) -> Value {
    json!({
        "id": channel.id,
        "name": channel.name,
        "mention": format!("<#{}>", channel.id),
    })
}

fn is_writable(channel: u8) -> bool {
    matches!(
        channel,
        kind::TEXT
            | kind::VOICE
            | kind::ANNOUNCEMENT
            | kind::ANNOUNCEMENT_THREAD
            | kind::PUBLIC_THREAD
            | kind::PRIVATE_THREAD
            | kind::FORUM
            | kind::MEDIA
    )
}

fn kind_name(channel: u8) -> &'static str {
    match channel {
        kind::ANNOUNCEMENT => "announcement",
        kind::VOICE => "voice",
        kind::FORUM => "forum",
        kind::MEDIA => "media",
        kind::ANNOUNCEMENT_THREAD | kind::PUBLIC_THREAD | kind::PRIVATE_THREAD => "thread",
        _ => "text",
    }
}
