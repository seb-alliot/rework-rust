//! Finding the message of a suggestion on Discord, wherever it went.
use runique::prelude::serde_json::{self, Value};

use base_discord::{
    DiscordError,
    requests::messages::{self, Page, Posted},
    server_content::channels,
};

/// The message of a suggestion, as Discord has it.
pub struct PublicMessage {
    pub channel_id: String,
    pub message_id: String,
    pub is_pinned: bool,
}

impl From<Posted> for PublicMessage {
    fn from(posted: Posted) -> Self {
        Self {
            channel_id: posted.channel_id,
            message_id: posted.id,
            is_pinned: posted.pinned,
        }
    }
}

/// Whether `message` is the one of the suggestion `id`: its identifier is at the foot of
/// the embed, or in the components it became.
fn shows(message: &Posted, id: &str) -> bool {
    let in_footer = |embed: &Value| {
        let footer = embed["footer"]["text"].as_str();
        footer.is_some_and(|footer| footer.contains(id))
    };
    message.embeds.iter().any(in_footer)
        || serde_json::to_string(&message.components).is_ok_and(|parts| parts.contains(id))
}

/// The message of the suggestion, looked for where it was posted.
pub(crate) async fn find(
    id: &str,
    channel_id: Option<&str>,
    message_id: Option<&str>,
) -> Result<Option<PublicMessage>, DiscordError> {
    let Some(channel_id) = channel_id else {
        return Ok(None);
    };
    let Some(channel) = channels::read(channel_id).await? else {
        return Ok(None);
    };
    // A thread has the identifier of the message it starts from.
    if channel.is_thread()
        && let Some(parent_id) = channel.parent_id.as_deref()
        && let Some(start) = messages::read(parent_id, channel_id).await?
        && shows(&start, id)
    {
        return Ok(Some(start.into()));
    }
    if let Some(message_id) = message_id
        && let Some(posted) = messages::read(channel_id, message_id).await?
        && shows(&posted, id)
    {
        return Ok(Some(posted.into()));
    }
    let latest = match messages::history(channel_id, 100, Page::Latest).await {
        Err(DiscordError::Refused(_)) => Vec::new(),
        latest => latest?,
    };
    let found = latest.into_iter().find(|message| shows(message, id));
    Ok(found.map(PublicMessage::from))
}
