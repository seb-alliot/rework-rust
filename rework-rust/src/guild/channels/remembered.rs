//! What each message of a server asks for again, kept a few seconds in memory: Redis isn't
//! asked every time.
use std::{
    sync::{Mutex, PoisonError},
    time::Instant,
};

use runique::prelude::*;

/// As the memory of the TypeScript bot, in front of Redis too.
const FRESH_FOR: Duration = Duration::from_secs(5);
const FORGOTTEN_AFTER: Duration = Duration::from_secs(600);

struct Known<T: ?Sized> {
    value: Arc<T>,
    read_at: Instant,
}

/// By server.
pub(crate) struct Remembered<T: ?Sized>(Mutex<HashMap<String, Known<T>>>);

pub(crate) enum Recalled<T: ?Sized> {
    Fresh(Arc<T>),
    /// To read again; what was known until now, if anything.
    Due(Option<Arc<T>>),
}

impl<T: ?Sized> Remembered<T> {
    pub fn new() -> Self {
        Self(Mutex::new(HashMap::new()))
    }

    /// It is due for a single message: the others go on with what was known.
    pub fn recall(&self, guild_id: &str) -> Recalled<T> {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        match all.get_mut(guild_id) {
            Some(known) if known.read_at.elapsed() <= FRESH_FOR => {
                Recalled::Fresh(known.value.clone())
            }
            Some(known) => {
                known.read_at = Instant::now();
                Recalled::Due(Some(known.value.clone()))
            }
            None => Recalled::Due(None),
        }
    }

    pub fn keep(&self, guild_id: &str, value: &Arc<T>) {
        let known = Known {
            value: value.clone(),
            read_at: Instant::now(),
        };
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.retain(|_, known| known.read_at.elapsed() < FORGOTTEN_AFTER);
        all.insert(guild_id.to_string(), known);
    }

    pub fn forget(&self, guild_id: &str) {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.remove(guild_id);
    }
}
