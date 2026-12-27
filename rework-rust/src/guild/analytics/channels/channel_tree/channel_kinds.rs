//! The kinds of channels, and what each category holds.
use std::collections::HashMap;

use base_discord::server_content::server::{Channel, Server, kind};

pub(crate) fn is_voice(channel: &Channel) -> bool {
    matches!(channel.kind, kind::VOICE | kind::STAGE)
}

pub(crate) fn is_forum(channel: &Channel) -> bool {
    matches!(channel.kind, kind::FORUM | kind::MEDIA)
}

pub(crate) fn is_text(channel: &Channel) -> bool {
    is_forum(channel) || matches!(channel.kind, kind::TEXT | kind::ANNOUNCEMENT)
}

pub(crate) fn kind_name(channel: &Channel) -> &'static str {
    if is_voice(channel) {
        "voice"
    } else if is_forum(channel) {
        "forum"
    } else {
        "text"
    }
}

/// The channels of a category, or those without any, the voice ones last.
pub(crate) fn channels_inside<'a>(server: &'a Server, category: Option<&str>) -> Vec<&'a Channel> {
    let mut channels: Vec<&Channel> = server
        .channels
        .iter()
        .filter(|channel| is_text(channel) || is_voice(channel))
        .filter(|channel| channel.parent_id() == category)
        .collect();
    channels.sort_by_key(|channel| (is_voice(channel), channel.position));
    channels
}

/// The categories of the server, in their order.
pub(crate) fn categories(server: &Server) -> Vec<&Channel> {
    let mut categories: Vec<&Channel> = server
        .channels
        .iter()
        .filter(|channel| channel.kind == kind::CATEGORY)
        .collect();
    categories.sort_by_key(|category| category.position);
    categories
}

/// The channels of a server by identifier, for a reading that looks many up.
pub(crate) struct ChannelsById<'a>(HashMap<&'a str, &'a Channel>);

impl<'a> ChannelsById<'a> {
    pub(crate) fn of(server: &'a Server) -> Self {
        let channels = server.channels.iter();
        Self(
            channels
                .map(|channel| (channel.id.as_str(), channel))
                .collect(),
        )
    }

    pub(crate) fn get(&self, id: &str) -> Option<&'a Channel> {
        self.0.get(id).copied()
    }

    /// The channel around the thread `id`, or `id` itself, as
    /// `Server::channel_around` says.
    pub(crate) fn around<'b>(&self, id: &'b str) -> &'b str
    where
        'a: 'b,
    {
        self.get(id)
            .filter(|channel| channel.is_thread())
            .and_then(Channel::parent_id)
            .unwrap_or(id)
    }
}
