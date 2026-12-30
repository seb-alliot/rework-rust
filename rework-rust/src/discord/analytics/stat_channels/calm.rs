//! Waiting for the arrivals and the departures of a server to stop: Discord lets a channel
//! change its name twice in ten minutes, so they are counted together. A restart forgets
//! the wait; the next round of all the servers makes up for it.
use std::{
    sync::{Mutex, PoisonError},
    time::Instant,
};

use runique::prelude::{AEngine, Duration, HashMap, LazyLock, tokio};

const CALM: Duration = Duration::from_secs(15);

/// When each server will have been calm long enough, for those somebody waits for.
static CALM_AT: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Mutex::default);

/// Renames the channels of the server fifteen seconds after the last call.
pub fn wait_for(engine: &AEngine, guild_id: &str) {
    let mut calm_at = CALM_AT.lock().unwrap_or_else(PoisonError::into_inner);
    let before = calm_at.insert(guild_id.to_string(), Instant::now() + CALM);
    if before.is_some() {
        // The wait under way sees that it lasts longer.
        return;
    }
    let (engine, guild_id) = (engine.clone(), guild_id.to_string());
    tokio::spawn(async move {
        while let Some(left) = time_left(&guild_id) {
            tokio::time::sleep(left).await;
        }
        super::rename_in(&engine, &guild_id).await;
    });
}

/// `None` once the wait is over: the next arrival starts another.
fn time_left(guild_id: &str) -> Option<Duration> {
    let mut calm_at = CALM_AT.lock().unwrap_or_else(PoisonError::into_inner);
    let left = calm_at
        .get(guild_id)?
        .checked_duration_since(Instant::now());
    let left = left.filter(|left| !left.is_zero());
    if left.is_none() {
        calm_at.remove(guild_id);
    }
    left
}
