//! The raids noticed by how many join in a short time.
// Bot: raidProtectionService.ts, `trackJoinAndDetectRaid`.
use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use runique::prelude::*;

use crate::emergency::on_server::begin_raid_mode;
use entities_protection::raid_protection_config::Model;

/// When the last ones joined, by server.
type Recent = HashMap<String, Vec<Instant>>;

static RECENT: LazyLock<Mutex<Recent>> = LazyLock::new(Mutex::default);

fn recent() -> MutexGuard<'static, Recent> {
    RECENT.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Counts one more arrival, a bot too, and turns the raid mode on when they are too many.
pub(super) async fn follow(engine: &AEngine, settings: &Model) -> Result<(), DbErr> {
    if !settings.anti_raid_enabled {
        return Ok(());
    }
    let seconds = u64::try_from(settings.anti_raid_join_window_sec).unwrap_or(0);
    let count = count_one(&settings.guild_id, Duration::from_secs(seconds));
    let most = usize::try_from(settings.anti_raid_join_threshold).unwrap_or(0);
    if settings.raid_mode_active || count < most {
        return Ok(());
    }
    begin_raid_mode(engine, &settings.guild_id).await
}

/// How many joined within `window`, this one included.
fn count_one(guild_id: &str, window: Duration) -> usize {
    let mut recent = recent();
    let joined = recent.entry(guild_id.to_string()).or_default();
    joined.retain(|at| at.elapsed() < window);
    joined.push(Instant::now());
    joined.len()
}

/// Starts counting again: the raid is over, and those who took part in it must not start
/// the raid mode once more.
pub fn forget(guild_id: &str) {
    recent().remove(guild_id);
}
