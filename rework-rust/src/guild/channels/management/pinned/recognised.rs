//! Telling a pinned message from the others the bot writes, even when Discord announces
//! it before it is known here: the dashboard and the bot are two programs, and both post.
use runique::{aliases::ADb, prelude::*};

use super::of_channel;
use base_redis::shared_with_bot::{forget_key, keep_text, kept_text};

/// Longer than Discord takes to answer, in seconds.
const POSTING_FOR: u64 = 30;
/// How long the message posted is known by itself, in seconds: past that the row tells.
const POSTED_FOR: u64 = 120;
const PAUSE: Duration = Duration::from_millis(500);
/// The pauses that make [`POSTING_FOR`].
const MOST_PAUSES: usize = 60;
/// The TypeScript bot says nothing while it posts: the time it takes to write the row.
const PAUSES_FOR_THE_OTHER_BOT: usize = 6;

fn posting(channel_id: &str) -> String {
    format!("sticky-posting:{channel_id}")
}

fn posted(message_id: &str) -> String {
    format!("sticky-posted:{message_id}")
}

/// To call before Discord is asked.
pub(super) async fn starting(engine: &AEngine, channel_id: &str) {
    keep_text(engine, &posting(channel_id), "1", POSTING_FOR).await;
}

/// To call once it answered, with the message it gave if any.
pub(super) async fn done(engine: &AEngine, channel_id: &str, message_id: Option<&str>) {
    if let Some(message_id) = message_id {
        keep_text(engine, &posted(message_id), "1", POSTED_FOR).await;
    }
    forget_key(engine, &posting(channel_id)).await;
}

/// Whether a message of the bot, or of the webhook `webhook_id`, is the pinned one of its
/// channel. It waits for a posting under way to end.
pub async fn is_pinned(
    engine: &AEngine,
    guild_id: &str,
    channel_id: &str,
    message_id: &str,
    webhook_id: Option<&str>,
) -> Result<bool, DbErr> {
    let db: &ADb = &engine.db;
    let Some(sticky) = of_channel(db, guild_id, channel_id).await? else {
        return Ok(false);
    };
    if sticky.last_message_id.as_deref() == Some(message_id) {
        return Ok(true);
    }
    if webhook_id.is_some() {
        // Its webhook, kept before it posts, writes nothing else.
        return Ok(sticky.webhook_id.as_deref() == webhook_id);
    }

    for _ in 0..MOST_PAUSES {
        if kept_text(engine, &posting(channel_id)).await.is_none() {
            break;
        }
        tokio::time::sleep(PAUSE).await;
    }
    for _ in 0..PAUSES_FOR_THE_OTHER_BOT {
        if kept_text(engine, &posted(message_id)).await.is_some() {
            return Ok(true);
        }
        let sticky = of_channel(db, guild_id, channel_id).await?;
        let Some(sticky) = sticky.filter(|sticky| sticky.enabled) else {
            return Ok(false);
        };
        let shown = sticky.last_message_id.as_deref();
        if shown == Some(message_id) {
            return Ok(true);
        }
        if shown.is_some_and(|shown| is_after(shown, message_id)) {
            // Another one was pinned since.
            return Ok(false);
        }
        tokio::time::sleep(PAUSE).await;
    }
    Ok(false)
}

/// Whether the message `id` was written after the message `other`.
pub fn is_after(id: &str, other: &str) -> bool {
    (id.len(), id) > (other.len(), other)
}
