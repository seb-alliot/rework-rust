//! The invitations each member just made, in memory: who makes many at once may have lost
//! their account.
use std::{
    sync::{Mutex, PoisonError},
    time::Instant,
};

use runique::prelude::{Duration, HashMap, LazyLock};

use entities_protection::raid_protection_config::Model;

/// Between two alerts about the same member.
const TOLD_AGAIN_AFTER: Duration = Duration::from_secs(600);
/// Longer than any window.
const FORGOTTEN_AFTER: Duration = Duration::from_secs(24 * 3600);

struct Made {
    at: Vec<Instant>,
    latest: Instant,
    told_at: Option<Instant>,
}

/// By server and member.
static MADE: LazyLock<Mutex<HashMap<(String, String), Made>>> = LazyLock::new(Mutex::default);

/// Counts one more, and gives how many there are when the staff must be told.
pub fn too_many(settings: &Model, creator_id: &str) -> Option<usize> {
    let window = Duration::from_secs(u64::try_from(settings.invite_spam_window_sec).unwrap_or(0));
    let least = usize::try_from(settings.invite_spam_threshold).unwrap_or(0);
    let now = Instant::now();

    let mut all = MADE.lock().unwrap_or_else(PoisonError::into_inner);
    all.retain(|_, made| made.latest.elapsed() < FORGOTTEN_AFTER);
    let key = (settings.guild_id.clone(), creator_id.to_string());
    let made = all.entry(key).or_insert_with(|| Made {
        at: Vec::new(),
        latest: now,
        told_at: None,
    });
    made.at.retain(|at| now.duration_since(*at) < window);
    made.at.push(now);
    made.latest = now;

    let was_told = made
        .told_at
        .is_some_and(|told_at| now.duration_since(told_at) < TOLD_AGAIN_AFTER);
    if made.at.len() < least || was_told {
        return None;
    }
    made.told_at = Some(now);
    Some(made.at.len())
}
