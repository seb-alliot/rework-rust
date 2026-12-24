//! What Discord says of the menus of roles, kept for a moment: the page asks
//! about every menu each time it opens.
use std::{
    collections::HashMap,
    sync::{Arc, LazyLock},
    time::Duration,
};

use crate::{
    cache::discord_refusals,
    discord::{
        DiscordError,
        requests::{
            messages,
            recent::{Recent, STALE_TTL},
        },
        server_content::server,
    },
};

const KEPT: Duration = Duration::from_secs(30);

static SIZES: LazyLock<Recent<HashMap<String, i64>>> =
    LazyLock::new(|| Recent::new(KEPT, STALE_TTL));

static MESSAGES: LazyLock<Recent<bool>> = LazyLock::new(|| Recent::new(KEPT, KEPT));

/// How many members have each role of the server.
pub async fn role_sizes(guild_id: &str) -> Result<Arc<HashMap<String, i64>>, DiscordError> {
    SIZES
        .get(guild_id, false, server::ask_role_sizes(guild_id))
        .await
}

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
