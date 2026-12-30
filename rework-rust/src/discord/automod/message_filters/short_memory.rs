//! What was just read or done, by name, believed for a moment.
use std::{
    sync::{Mutex, MutexGuard, PoisonError},
    time::Instant,
};

use runique::prelude::{Arc, Duration, HashMap};

const MOST_KEPT: usize = 2000;

struct Known<T> {
    value: Arc<T>,
    since: Instant,
}

pub struct ShortMemory<T> {
    fresh_for: Duration,
    known: Mutex<HashMap<String, Known<T>>>,
}

impl<T> ShortMemory<T> {
    pub fn new(fresh_for: Duration) -> Self {
        Self {
            fresh_for,
            known: Mutex::default(),
        }
    }

    pub fn recall(&self, name: &str) -> Option<Arc<T>> {
        let all = self.all();
        let known = all.get(name)?;
        let is_fresh = known.since.elapsed() < self.fresh_for;
        is_fresh.then(|| Arc::clone(&known.value))
    }

    pub fn keep(&self, name: &str, value: T) -> Arc<T> {
        let value = Arc::new(value);
        let mut all = self.all();
        if all.len() >= MOST_KEPT {
            all.retain(|_, known| known.since.elapsed() < self.fresh_for);
        }
        if all.len() >= MOST_KEPT {
            all.clear();
        }
        let known = Known {
            value: Arc::clone(&value),
            since: Instant::now(),
        };
        all.insert(name.to_string(), known);
        value
    }

    pub fn forget(&self, name: &str) {
        self.all().remove(name);
    }

    fn all(&self) -> MutexGuard<'_, HashMap<String, Known<T>>> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
