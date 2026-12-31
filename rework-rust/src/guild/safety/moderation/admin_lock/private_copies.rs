//! The private messages about a request, sent to each of those who may decide: their
//! buttons go out once it is decided. They are kept in Redis, the decision being taken in
//! the bot as well as on the dashboard.
use runique::prelude::*;

use base_discord::requests::messages::{Message, SentInPrivate, edit};
use base_redis::shared_with_bot::{forget_key, keep, kept_as};

const KEPT_SECONDS: u64 = 30 * 24 * 3600;

/// A conversation, then the message in it.
type Copy = (String, String);

fn key_of(request_id: &str) -> String {
    format!("admin-lock-copies:{request_id}")
}

pub(super) async fn remember(engine: &AEngine, request_id: &str, copies: Vec<SentInPrivate>) {
    if copies.is_empty() {
        return;
    }
    let copies = copies.into_iter();
    let copies: Vec<Copy> = copies
        .map(|copy| (copy.channel_id, copy.message_id))
        .collect();
    keep(engine, &key_of(request_id), &copies, KEPT_SECONDS).await;
}

/// Writes `message` over each of them, which nobody can answer any more.
pub(super) async fn refresh(engine: &AEngine, request_id: &str, message: &Message) {
    let key = key_of(request_id);
    let Some(copies) = kept_as::<Vec<Copy>>(engine, &key).await else {
        return;
    };
    for (channel_id, message_id) in copies {
        if let Err(error) = edit(&channel_id, &message_id, message).await {
            tracing::debug!(%error, request_id, "message privé d'une demande non mis à jour");
        }
    }
    forget_key(engine, &key).await;
}
