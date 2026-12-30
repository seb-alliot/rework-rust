//! The wait an automatic answer keeps between two uses, in a channel or for a member. It
//! is kept in memory only: a restart forgets it.
use std::{
    sync::{Mutex, PoisonError},
    time::Instant,
};

use runique::prelude::*;

use super::rules::RuleSettings;

const FOR_EACH_MEMBER: &str = "MEMBER";
/// Beyond that many waits, those over are forgotten.
const FIRST_SWEEP: usize = 5000;

struct Waits {
    until: HashMap<String, Instant>,
    /// How many are kept before the next sweep: twice what the last one left, or many
    /// waits still running would have each message look at them all.
    next_sweep: usize,
}

static WAITS: LazyLock<Mutex<Waits>> = LazyLock::new(|| {
    Mutex::new(Waits {
        until: HashMap::new(),
        next_sweep: FIRST_SWEEP,
    })
});

/// Takes the turn of the answer: `false` while it waits, else it waits again from now.
pub fn claim(rule: &RuleSettings, channel_id: &str, user_id: &str) -> bool {
    let Some(seconds) = u64::try_from(rule.cooldown_seconds)
        .ok()
        .filter(|seconds| *seconds > 0)
    else {
        return true;
    };
    let whom = if rule.cooldown_scope == FOR_EACH_MEMBER {
        user_id
    } else {
        channel_id
    };
    let key = format!("{}:{whom}", rule.id);
    let now = Instant::now();
    let mut waits = WAITS.lock().unwrap_or_else(PoisonError::into_inner);
    if waits.until.get(&key).is_some_and(|until| *until > now) {
        return false;
    }
    if waits.until.len() >= waits.next_sweep {
        waits.until.retain(|_, until| *until > now);
        waits.next_sweep = Ord::max(FIRST_SWEEP, waits.until.len() * 2);
    }
    waits.until.insert(key, now + Duration::from_secs(seconds));
    true
}
