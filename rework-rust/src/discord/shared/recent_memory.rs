//! What is remembered of each message for half an hour at least, and an hour at most: Discord
//! only names a message when something happens to it.
use std::{mem, time::Instant};

use runique::prelude::{Duration, HashMap};

const TURN: Duration = Duration::from_secs(1800);
/// In each of the two halves.
const USUAL_MOST: usize = 50_000;

/// By the number of the message. The older half is dropped whole.
pub struct RecentMemory<T> {
    recent: HashMap<u64, T>,
    older: HashMap<u64, T>,
    since: Instant,
    most_kept: usize,
}

impl<T> Default for RecentMemory<T> {
    fn default() -> Self {
        Self::keeping(USUAL_MOST)
    }
}

impl<T> RecentMemory<T> {
    /// `most_kept` in each of the two halves.
    pub fn keeping(most_kept: usize) -> Self {
        Self {
            recent: HashMap::new(),
            older: HashMap::new(),
            since: Instant::now(),
            most_kept,
        }
    }

    pub fn insert(&mut self, message_id: u64, kept: T) {
        if self.recent.len() >= self.most_kept || self.since.elapsed() > TURN {
            self.older = mem::take(&mut self.recent);
            self.since = Instant::now();
        }
        self.recent.insert(message_id, kept);
    }

    pub fn get(&self, message_id: u64) -> Option<&T> {
        let found = self.recent.get(&message_id);
        found.or_else(|| self.older.get(&message_id))
    }

    pub fn get_mut(&mut self, message_id: u64) -> Option<&mut T> {
        let found = self.recent.get_mut(&message_id);
        found.or_else(|| self.older.get_mut(&message_id))
    }
}
