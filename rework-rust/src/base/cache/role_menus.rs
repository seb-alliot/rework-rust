//! What Discord says of the menus of roles, kept for a moment: the page asks
//! about every menu each time it opens.
use std::{collections::HashMap, sync::LazyLock, time::Duration};

use runique::prelude::AEngine;

use crate::{discord_refusals, from_discord::FromDiscord};
use base_discord::{
    DiscordError,
    requests::{messages, recent::Recent},
    server_content::server,
};

const KEPT: Duration = Duration::from_secs(30);

/// Discord answers this one rarely: three times, then once every forty seconds.
const SIZES: FromDiscord = FromDiscord {
    fresh: Duration::from_secs(45),
    shown: Duration::from_secs(600),
};

static MESSAGES: LazyLock<Recent<bool>> = LazyLock::new(|| Recent::new(KEPT, KEPT));

/// How many members have each role of the server. The writes of the dashboard don't
/// empty it: there would be too many questions.
pub async fn role_sizes(
    engine: &AEngine,
    guild_id: &str,
) -> Result<HashMap<String, i64>, DiscordError> {
    let key = format!("discord-role-sizes:{guild_id}");
    let guild_id = guild_id.to_owned();
    let ask = move || {
        let guild_id = guild_id.clone();
        async move { server::ask_role_sizes(&guild_id).await }
    };
    SIZES.read(engine, key, ask).await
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
