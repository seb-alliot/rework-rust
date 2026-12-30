//! How long a member waits between two gains. Kept in memory, as in the TypeScript bot: a
//! restart only gives one gain sooner.
use std::{
    sync::{Mutex, MutexGuard, PoisonError},
    time::Instant,
};

use runique::prelude::{Duration, HashMap};

/// The waits already over are forgotten each time this many more were begun.
const FORGET_EVERY: usize = 2048;

#[derive(Default)]
struct Waits {
    /// When each one ends.
    ends: HashMap<String, Instant>,
    begun: usize,
}

#[derive(Default)]
pub struct Cooldowns(Mutex<Waits>);

impl Cooldowns {
    fn waits(&self) -> MutexGuard<'_, Waits> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn is_over(&self, key: &str) -> bool {
        let waits = self.waits();
        waits.ends.get(key).is_none_or(|end| *end <= Instant::now())
    }

    /// Begins a new wait; `false`, and nothing begun, while the last one isn't over: of two
    /// messages at once, one only gives something.
    pub fn begin(&self, key: &str, wait: Duration) -> bool {
        let now = Instant::now();
        let mut waits = self.waits();
        if waits.ends.get(key).is_some_and(|end| *end > now) {
            return false;
        }
        waits.begun += 1;
        if waits.begun >= FORGET_EVERY {
            waits.begun = 0;
            waits.ends.retain(|_, end| *end > now);
        }
        waits.ends.insert(key.to_string(), now + wait);
        true
    }
}
