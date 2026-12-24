//! The channels of a server, to choose from.
pub mod auto_threads;
pub mod by_channel;
pub mod channel_analysis;
pub mod channel_health;
pub mod channel_link_invites;
pub mod channel_links;
pub mod management_settings;
pub mod sticky_messages;
mod temp_voice_policy;
pub mod thread_drafts;
pub mod thread_panels;
pub mod thread_rows;

use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;
use runique::translation::t;

use super::access::InGuild;
use crate::{
    common::{
        format::name_sort_key,
        response::{Failure, json_error},
    },
    discord::server::{self, Channel, Server, kind},
};

/// `GET /channels`
pub async fn list(member: InGuild) -> Result<Response, Failure> {
    let server = server::server(&member.guild_id).await?;
    let Some(server) = &*server else {
        return Ok(json_error(
            StatusCode::NOT_FOUND,
            &t("api.discord_server_not_found"),
        ));
    };
    Ok(Json(json!({
        "textChannels": writable(server),
        "voiceChannels": voice(server),
        "categories": categories(server),
    }))
    .into_response())
}

/// Those the bot may write in, with their kind.
pub fn writable(server: &Server) -> Vec<Value> {
    sorted(server, is_writable)
        .map(|channel| {
            let mut item = shown(channel);
            item["type"] = kind_name(channel.kind).into();
            item
        })
        .collect()
}

pub fn voice(server: &Server) -> Vec<Value> {
    sorted(server, |kind| matches!(kind, kind::VOICE | kind::STAGE))
        .map(shown)
        .collect()
}

pub fn categories(server: &Server) -> Vec<Value> {
    sorted(server, |kind| kind == kind::CATEGORY)
        .map(shown)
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

fn shown(channel: &Channel) -> Value {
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
