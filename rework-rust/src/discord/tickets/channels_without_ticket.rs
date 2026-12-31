//! The channels and threads known to hold no ticket: every message of every server is looked
//! at, and almost none is in one.
// Bot: ticketChannelLookup.ts.
use std::sync::{Mutex, MutexGuard, PoisonError};

use runique::{
    chrono::TimeDelta,
    prelude::{serde_json::Value, *},
};

use base_database::db::now;
use base_writing::format::created_at_of_id;
use discord_shared::{
    failures::Failed,
    module::{Request, Requested},
    recent_memory::RecentMemory,
};
use entities_support::ticket;
use guild_tickets::foreign_tickets::FORGET_CHANNELS;

/// A ticket is written down a few seconds after its channel is made: past that, a channel
/// without one never gets any, unless the dashboard attaches one, which [`FORGET`] tells.
const SETTLED_MINUTES: i64 = 10;

static WITHOUT_TICKET: LazyLock<Mutex<RecentMemory<bool>>> = LazyLock::new(Mutex::default);

fn without_ticket() -> MutexGuard<'static, RecentMemory<bool>> {
    WITHOUT_TICKET
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

/// `false` when no ticket, whatever became of it, has this channel or this thread. Before
/// any other look for the ticket of a message.
pub async fn may_hold_ticket(db: &ADb, channel_id: &str) -> Result<bool, DbErr> {
    let Ok(id) = channel_id.parse::<u64>() else {
        return Ok(false);
    };
    if without_ticket().get(id) == Some(&true) {
        return Ok(false);
    }
    let found = search!(ticket::Entity => or(ChannelId eq channel_id, ThreadId eq channel_id))
        .count(db)
        .await?;
    if found > 0 {
        return Ok(true);
    }
    let settled = now() - TimeDelta::minutes(SETTLED_MINUTES);
    if created_at_of_id(channel_id).is_some_and(|made| made < settled) {
        without_ticket().insert(id, true);
    }
    Ok(false)
}

/// What the dashboard asks once it attached tickets to channels already there.
pub const FORGET: Requested = Requested {
    name: FORGET_CHANNELS,
    run: |request| Box::pin(forget(request)),
};

/// `{ channelIds }`.
async fn forget(request: &Request) -> Result<Value, Failed> {
    let Some(channel_ids) = request.body["channelIds"].as_array() else {
        return Err(Failed::Undelivered("salons à oublier illisibles"));
    };
    let ids = channel_ids.iter().filter_map(Value::as_str);
    let mut known = without_ticket();
    for id in ids.filter_map(|id| id.parse().ok()) {
        known.insert(id, false);
    }
    Ok(Value::Null)
}
