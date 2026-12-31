//! What was said in the trap, kept as a proof.
use runique::{aliases::ADb, prelude::tracing};

use base_discord::server_content::channels;
use guild_tickets::cycle::{
    NotDone,
    ending::transcript_writing::{MESSAGES, address_of, everything_in, write_these},
};

/// The address of the transcript; `None` when it couldn't be written, which doesn't let
/// the member go.
pub async fn write(db: &ADb, guild_id: &str, channel_id: &str) -> Option<String> {
    match written(db, guild_id, channel_id).await {
        Ok(transcript_id) => Some(address_of(&transcript_id)),
        Err(why) => {
            tracing::error!(%why, guild_id, channel_id, "salon piège non transcrit");
            None
        }
    }
}

async fn written(db: &ADb, guild_id: &str, channel_id: &str) -> Result<String, NotDone> {
    let channel = channels::read(channel_id).await?;
    let channel = channel.ok_or_else(|| NotDone::Failed("salon introuvable".to_string()))?;
    let messages = everything_in(channel_id).await?;
    write_these(db, &channel, guild_id, MESSAGES, (&messages, &[])).await
}
