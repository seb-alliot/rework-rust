//! The requests to join a private thread that wait for an answer: a single one at a time
//! for each member. In Redis, a restart doesn't forget them.
use runique::prelude::AEngine;

use base_redis::shared_with_bot::{forget_key, keep, kept_as};

/// Without an answer for so many seconds, the member may ask again.
const WAITS_FOR: u64 = 30 * 60;

/// Outside `guild:{id}:`, which every button used on the server empties.
fn key_of(thread_id: &str, member_id: &str) -> String {
    format!("tpanel:request:{thread_id}:{member_id}")
}

/// The message of the thread that holds the request of the member.
pub async fn waiting(engine: &AEngine, thread_id: &str, member_id: &str) -> Option<String> {
    kept_as(engine, &key_of(thread_id, member_id)).await
}

pub async fn remember(engine: &AEngine, thread_id: &str, member_id: &str, message_id: &str) {
    let key = key_of(thread_id, member_id);
    keep(engine, &key, message_id, WAITS_FOR).await;
}

/// The request was answered.
pub async fn forget(engine: &AEngine, thread_id: &str, member_id: &str) {
    forget_key(engine, &key_of(thread_id, member_id)).await;
}
