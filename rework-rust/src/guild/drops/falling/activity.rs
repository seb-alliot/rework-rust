//! A drop may wait until the members talk in its channel.
use std::{
    sync::{Mutex, PoisonError},
    time::Instant,
};

use runique::chrono::TimeDelta;
use runique::prelude::*;

use super::super::settings::Activity;
use base_discord::requests::messages::{Page, history};

/// A channel isn't read more often for a drop that waits.
const READ_EVERY: Duration = Duration::from_secs(5 * 60);
/// What Discord gives at once.
const MOST_READ: u8 = 100;
/// The start of 2015, which the identifiers of Discord count from.
const DISCORD_STARTED_MS: i64 = 1_420_070_400_000;

/// When the channel was last read, by settings that wait. A restart only costs one more
/// reading.
static READ_AT: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Mutex::default);

/// Whether the members talked enough lately. Between two readings, the channel is said to
/// be quiet.
pub(super) async fn is_lively(
    config_id: &str,
    channel_id: &str,
    activity: &Activity,
    now: NaiveDateTime,
) -> bool {
    if !is_reading_due(config_id) {
        return false;
    }
    let since = now - TimeDelta::minutes(activity.window_minutes.into());
    let written = written_since(channel_id, since).await;
    i32::try_from(written).unwrap_or(i32::MAX) >= activity.min_messages
}

/// Says it no longer waits: the next drop reads the channel at once.
pub(super) fn forget(config_id: &str) {
    let mut read_at = READ_AT.lock().unwrap_or_else(PoisonError::into_inner);
    read_at.remove(config_id);
}

fn is_reading_due(config_id: &str) -> bool {
    let mut read_at = READ_AT.lock().unwrap_or_else(PoisonError::into_inner);
    read_at.retain(|_, read_at| read_at.elapsed() < READ_EVERY);
    if read_at.contains_key(config_id) {
        return false;
    }
    read_at.insert(config_id.to_string(), Instant::now());
    true
}

/// How many messages the members wrote since: neither those of the bots, nor those
/// Discord writes. A channel out of reach counts as a quiet one.
async fn written_since(channel_id: &str, since: NaiveDateTime) -> usize {
    let started = since.and_utc().timestamp_millis() - DISCORD_STARTED_MS;
    let after = (started << 22).to_string();
    let messages = match history(channel_id, MOST_READ, Page::After(&after)).await {
        Ok(messages) => messages,
        Err(error) => {
            tracing::debug!(%error, channel_id, "activité du salon d'un drop illisible");
            return 0;
        }
    };
    let by_members = messages.iter().filter(|message| {
        // A text, an answer to one, and the commands: the other kinds are Discord's.
        let is_written = matches!(message.kind, 0 | 19 | 20 | 23);
        is_written && !message.author.bot && message.webhook_id.is_none()
    });
    by_members.count()
}
