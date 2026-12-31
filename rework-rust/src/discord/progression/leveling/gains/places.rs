//! Whether a server keeps a member, or the place they are in, out of all progression.
use runique::prelude::tracing;

use base_discord::server_content::{channels, server};
use discord_shared::server::{
    progression::{self, Place},
    server_settings::ServerSettings,
};

/// What is around a channel.
struct Around {
    parent_id: Option<String>,
    is_thread: bool,
}

pub async fn is_kept_out(
    settings: Option<&ServerSettings>,
    guild_id: &str,
    user_id: &str,
    role_ids: &[String],
    channel_id: &str,
) -> bool {
    let Some(settings) = settings else {
        return false;
    };
    // Discord is only asked by the servers that keep a channel out.
    let listed = settings.progression_blacklist_channel_ids.as_deref();
    let around = match listed {
        Some([_, ..]) => around(guild_id, channel_id).await,
        _ => None,
    };
    let place = Place {
        channel_id,
        parent_id: around.as_ref().and_then(|found| found.parent_id.as_deref()),
        is_thread: around.as_ref().is_some_and(|found| found.is_thread),
    };
    progression::is_kept_out(settings, user_id, role_ids, Some(place)).await
}

/// In what is kept of the server, else asked of Discord: a thread may be missing there.
async fn around(guild_id: &str, channel_id: &str) -> Option<Around> {
    if let Ok(known) = server::server(guild_id).await
        && let Some(server) = (*known).as_ref()
        && let Some(channel) = server.channel(channel_id)
    {
        return Some(Around {
            parent_id: channel.parent_id().map(str::to_string),
            is_thread: channel.is_thread(),
        });
    }
    match channels::read(channel_id).await {
        Ok(found) => found.map(|channel| Around {
            is_thread: channel.is_thread(),
            parent_id: channel.parent_id,
        }),
        Err(error) => {
            tracing::warn!(%error, guild_id, channel_id, "salon illisible");
            None
        }
    }
}
