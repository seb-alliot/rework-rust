//! What was just read or done, by name, believed for a moment: what every message asks for
//! isn't read each time.
use std::{
    collections::HashMap,
    convert::Infallible,
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant},
};

use base_locks::LockAnyway;

const USUAL_MOST: usize = 2000;
/// Few servers are active enough to fill it: more are known than are kept elsewhere.
const MOST_SERVERS: usize = 20_000;

struct Known<T: ?Sized> {
    value: Arc<T>,
    since: Instant,
}

pub struct ShortMemory<T: ?Sized> {
    fresh_for: Duration,
    most_kept: usize,
    known: Mutex<HashMap<String, Known<T>>>,
}

pub enum Recalled<T: ?Sized> {
    Fresh(Arc<T>),
    /// To read again; what was known until now, if anything.
    Due(Option<Arc<T>>),
}

impl<T: ?Sized> ShortMemory<T> {
    pub fn new(fresh_for: Duration) -> Self {
        Self {
            fresh_for,
            most_kept: USUAL_MOST,
            known: Mutex::default(),
        }
    }

    /// Something small of each server, under its id.
    pub fn of_servers(fresh_for: Duration) -> Self {
        Self {
            most_kept: MOST_SERVERS,
            ..Self::new(fresh_for)
        }
    }

    pub fn recall(&self, name: &str) -> Option<Arc<T>> {
        let all = self.all();
        let known = all.get(name)?;
        let is_fresh = known.since.elapsed() < self.fresh_for;
        is_fresh.then(|| Arc::clone(&known.value))
    }

    /// It is due for a single caller: the others go on with what was known.
    pub fn recall_or_due(&self, name: &str) -> Recalled<T> {
        let mut all = self.all();
        let Some(known) = all.get_mut(name) else {
            return Recalled::Due(None);
        };
        let value = Arc::clone(&known.value);
        if known.since.elapsed() < self.fresh_for {
            return Recalled::Fresh(value);
        }
        known.since = Instant::now();
        Recalled::Due(Some(value))
    }

    /// What is known under `name`, else what `read` brings back.
    pub async fn recent<V: Into<Arc<T>>, E>(
        &self,
        name: &str,
        read: impl Future<Output = Result<V, E>>,
    ) -> Result<Arc<T>, E> {
        if let Recalled::Fresh(known) = self.recall_or_due(name) {
            return Ok(known);
        }
        Ok(self.keep(name, read.await?))
    }

    /// [`Self::recent`], for a reading that says itself what to believe when it fails.
    pub async fn recent_anyway<V: Into<Arc<T>>>(
        &self,
        name: &str,
        read: impl Future<Output = V>,
    ) -> Arc<T> {
        let Ok(known) = self
            .recent(name, async { Ok::<_, Infallible>(read.await) })
            .await;
        known
    }

    pub fn keep(&self, name: &str, value: impl Into<Arc<T>>) -> Arc<T> {
        let value = value.into();
        let mut all = self.all();
        if all.len() >= self.most_kept {
            all.retain(|_, known| known.since.elapsed() < self.fresh_for);
        }
        if all.len() >= self.most_kept {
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
        self.known.lock_anyway()
    }
}
