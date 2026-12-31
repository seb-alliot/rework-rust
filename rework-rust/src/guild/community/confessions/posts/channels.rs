//! The channels of the confessions, and the log only the staff may read.
use runique::prelude::tracing;

use crate::{settings::Settings, settings_changes::is_hidden};
use base_discord::server_content::{
    channels::{self, Found},
    server,
};

/// The channel when the bot can write in it; Discord out of reach, it can't.
pub(super) async fn writable(guild_id: &str, channel_id: Option<&str>) -> Option<Found> {
    match channels::to_write_in(guild_id, channel_id?).await {
        Ok(found) => found,
        Err(error) => {
            tracing::warn!(%error, guild_id, "salon des confessions illisible");
            None
        }
    }
}

/// The log of the staff, when neither the members nor the confessions are in it: only
/// there may a name or a text not published be written.
pub(super) async fn private_log(guild_id: &str, settings: &Settings) -> Option<Found> {
    let log = log_apart(guild_id, settings).await?;
    // Who may see it is read as it is now.
    let server = match server::read_again(guild_id).await {
        Ok(server) => server,
        Err(error) => {
            tracing::warn!(%error, guild_id, "serveur illisible, journal tenu pour public");
            return None;
        }
    };
    let server = (*server).as_ref()?;
    is_hidden(server, &log).then_some(log)
}

/// The log, private or not, as long as it isn't the channel of the confessions: an old
/// setting may still name a public one.
pub(super) async fn log_apart(guild_id: &str, settings: &Settings) -> Option<Found> {
    let log_id = settings.log_channel_id.as_deref()?;
    if settings.channel_id.as_deref() == Some(log_id) {
        return None;
    }
    writable(guild_id, Some(log_id)).await
}
