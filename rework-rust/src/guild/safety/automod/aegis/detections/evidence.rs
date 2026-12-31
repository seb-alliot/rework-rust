//! The proof of a detection: a transcript of the channel around the message, taken
//! before it is removed.
// Bot: aegisEvidence.ts.
use runique::{
    aliases::ADb,
    prelude::{serde_json::Value, tracing},
};

use base_discord::{requests::api::as_bot, server_content::channels};
use base_web::response::Failure;
use base_writing::sent_values::cut_text;
use guild_tickets::cycle::ending::transcript_writing::{MESSAGES, address_of, write_these};

/// A few messages from before are kept: an insult is judged with what led to it.
pub const USUAL_CONTEXT: usize = 10;
const LONGEST_EXCERPT: usize = 200;

/// The address of the transcript, `None` when nothing could be read: the staff decides
/// without it. It holds `context` messages, beside the one it is about.
pub async fn capture(
    db: &ADb,
    guild_id: &str,
    channel_id: &str,
    message_id: Option<&str>,
    context: usize,
) -> Option<String> {
    let captured = async {
        let Some(channel) = channels::read(channel_id).await? else {
            return Ok(None);
        };
        // Its row comes from the bot, but a channel may have moved elsewhere since.
        if channel.guild_id.as_deref() != Some(guild_id) || !channel.takes_messages() {
            return Ok(None);
        }
        // The message itself with those before it: Discord gives the newest first.
        let around = message_id.map_or_else(String::new, |id| format!("&before={}", after(id)));
        let most = context + usize::from(message_id.is_some());
        let path = format!("/channels/{}/messages?limit={most}{around}", channel.id);
        let mut messages: Vec<Value> = as_bot(&path).await?;
        if messages.is_empty() {
            return Ok(None);
        }
        messages.reverse();
        let written = write_these(db, &channel, guild_id, MESSAGES, (&messages, &[])).await;
        match written {
            Ok(id) => Ok(Some(address_of(&id))),
            Err(why) => {
                tracing::warn!(%why, guild_id, channel_id, "preuve non enregistrée");
                Ok(None)
            }
        }
    };
    captured.await.unwrap_or_else(|error: Failure| {
        tracing::warn!(?error, guild_id, channel_id, "preuve non capturée");
        None
    })
}

/// The identifier just after `id`: "before" it includes `id`.
fn after(id: &str) -> String {
    id.parse::<u64>()
        .map_or_else(|_| id.to_string(), |id| id.saturating_add(1).to_string())
}

/// The reason of a sanction with what was written: the proof is read in the record.
pub fn with_excerpt(reason: &str, excerpt: Option<&str>) -> String {
    let words: Vec<&str> = excerpt.unwrap_or_default().split_whitespace().collect();
    let flat = words.join(" ");
    if flat.is_empty() {
        return reason.to_string();
    }
    let shown = if flat.encode_utf16().count() > LONGEST_EXCERPT {
        format!("{}…", cut_text(&flat, LONGEST_EXCERPT - 1))
    } else {
        flat
    };
    format!("{reason} : « {shown} »")
}
