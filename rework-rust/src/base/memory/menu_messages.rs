//! Whether the messages of the menus of roles are still on Discord, kept for a moment:
//! the page asks about every menu each time it opens.
use std::{sync::LazyLock, time::Duration};

use crate::discord_refusals;
use base_discord::{
    DiscordError,
    requests::{messages, recent::Recent},
};

const KEPT: Duration = Duration::from_secs(30);

static MESSAGES: LazyLock<Recent<bool>> = LazyLock::new(|| Recent::new(KEPT, KEPT));

/// Whether the message of a menu is still on Discord; `None` when Discord
/// doesn't say, which is no proof that it is gone.
pub async fn is_message_there(channel_id: &str, message_id: &str) -> Option<bool> {
    let path = format!("/channels/{channel_id}/messages/{message_id}");
    if discord_refusals::is_known(&path) {
        return None;
    }
    match MESSAGES
        .get(&path, false, messages::is_there(channel_id, message_id))
        .await
    {
        Ok(is_there) => Some(*is_there),
        Err(error) => {
            if let DiscordError::Refused(_) = error {
                discord_refusals::remember(path);
            }
            None
        }
    }
}
