//! The kinds of channels, and what each category holds.
use base::discord::server_content::server::{Channel, Server, kind};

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
