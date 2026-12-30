//! What was said in the trap, kept as a proof.
use runique::{
    aliases::ADb,
    prelude::{serde_json::Value, tracing},
};

use base_discord::{requests::api::as_bot, server_content::channels};
use guild_tickets::cycle::{
    NotDone,
    transcript_writing::{MESSAGES, address_of, write_these},
};

const PAGE: usize = 100;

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

/// Every message of the channel, the oldest first.
async fn everything_in(channel_id: &str) -> Result<Vec<Value>, NotDone> {
    let mut messages: Vec<Value> = Vec::new();
    loop {
        let before = messages.last().and_then(|message| message["id"].as_str());
        let before = before.map_or_else(String::new, |id| format!("&before={id}"));
        let path = format!("/channels/{channel_id}/messages?limit={PAGE}{before}");
        let page: Vec<Value> = as_bot(&path).await?;
        let is_last = page.len() < PAGE;
        messages.extend(page);
        if is_last {
            messages.reverse();
            return Ok(messages);
        }
    }
}
