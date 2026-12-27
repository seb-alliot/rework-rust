//! The channels of a server to pick from, by what they are for.
use runique::prelude::{
    Serialize,
    serde_json::{self, Value},
};

use super::server::{Channel, Server, kind};
use base_writing::format::name_sort_key;

/// A channel to pick.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Listed<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub mention: String,
    /// Among those the bot may write in only.
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub kind: Option<&'static str>,
    /// Missing for a category, `null` for a channel out of any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<Option<&'a str>>,
}

impl<'a> Listed<'a> {
    fn of(channel: &'a Channel) -> Self {
        Self {
            id: &channel.id,
            name: &channel.name,
            mention: format!("<#{}>", channel.id),
            kind: None,
            parent_id: None,
        }
    }

    fn with_parent(channel: &'a Channel) -> Self {
        Self {
            parent_id: Some(channel.parent_id()),
            ..Self::of(channel)
        }
    }
}

/// Those the bot may write in, with their kind and their category.
pub fn writable_channels(server: &Server) -> Vec<Listed<'_>> {
    sorted(server, is_writable)
        .map(|channel| Listed {
            kind: Some(kind_name(channel.kind)),
            ..Listed::with_parent(channel)
        })
        .collect()
}

pub fn voice_channels(server: &Server) -> Vec<Listed<'_>> {
    sorted(server, |kind| matches!(kind, kind::VOICE | kind::STAGE))
        .map(Listed::with_parent)
        .collect()
}

pub fn category_channels(server: &Server) -> Vec<Listed<'_>> {
    sorted(server, |kind| kind == kind::CATEGORY)
        .map(Listed::of)
        .collect()
}

/// [`writable_channels`] for those who read them as JSON.
pub fn writable(server: &Server) -> Vec<Value> {
    as_json(&writable_channels(server))
}

/// [`voice_channels`] for those who read them as JSON.
pub fn voice(server: &Server) -> Vec<Value> {
    as_json(&voice_channels(server))
}

/// [`category_channels`] for those who read them as JSON.
pub fn categories(server: &Server) -> Vec<Value> {
    as_json(&category_channels(server))
}

fn as_json(channels: &[Listed<'_>]) -> Vec<Value> {
    channels
        .iter()
        .map(|channel| serde_json::to_value(channel).expect("a channel holds texts only"))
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
