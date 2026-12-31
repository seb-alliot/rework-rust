//! Discord's answers, kept for a moment: it limits how often it can be asked.
use std::{
    collections::HashMap,
    sync::{Arc, Mutex as StdMutex},
    time::{Duration, Instant},
};

use runique::{
    prelude::tracing,
    tokio::{sync::Mutex, time::sleep},
};

use crate::DiscordError;
use base_locks::LockAnyway;

/// How long an older answer still serves when Discord doesn't give a new one.
pub const STALE_TTL: Duration = Duration::from_secs(600);
/// How long Discord isn't asked again after a failure: a revoked token would send it
/// a refusal per page, and too many refusals close Discord to the whole bot.
const PAUSE_AFTER_FAILURE: Duration = Duration::from_secs(10);
/// The least time between two questions when who asked the first left before its
/// answer: nothing says whether Discord refused it.
const PAUSE_AFTER_LEAVING: Duration = Duration::from_secs(1);
/// How many answers are kept before those too old to serve are dropped.
const MAX_KEPT: usize = 500;

struct Known<T> {
    value: Arc<T>,
    asked_at: Instant,
}

struct Failed {
    error: DiscordError,
    at: Instant,
}

struct Kept<T> {
    known: Option<Known<T>>,
    /// The last question, when Discord didn't answer it.
    failed: Option<Failed>,
    /// When the question without an answer yet was asked. Still there once the slot
    /// is free: who asked it left.
    left_at: Option<Instant>,
}

impl<T> Default for Kept<T> {
    fn default() -> Self {
        Self {
            known: None,
            failed: None,
            left_at: None,
        }
    }
}

impl<T> Kept<T> {
    /// Why Discord isn't asked again yet.
    fn paused(&self) -> Option<&DiscordError> {
        self.failed
            .as_ref()
            .filter(|failed| failed.at.elapsed() < PAUSE_AFTER_FAILURE)
            .map(|failed| &failed.error)
    }

    fn fail(&mut self, error: DiscordError) {
        let at = Instant::now();
        self.failed = Some(Failed { error, at });
    }

    fn know(&mut self, value: Arc<T>, asked_at: Instant) {
        self.known = Some(Known { value, asked_at });
        self.failed = None;
    }

    /// The last answer while it still serves, else the `error`.
    fn known_or(&self, stale: Duration, error: DiscordError) -> Result<Arc<T>, DiscordError> {
        self.known
            .as_ref()
            .filter(|known| known.asked_at.elapsed() < stale)
            .map(|known| Arc::clone(&known.value))
            .ok_or(error)
    }
}

/// Locked while Discord is asked: simultaneous requests share one answer, or one
/// failure.
type Slot<T> = Arc<Mutex<Kept<T>>>;

pub struct Recent<T> {
    /// How long an answer serves without asking again.
    ttl: Duration,
    /// How long it still serves when Discord doesn't answer.
    stale: Duration,
    /// Past this many answers, those too old to serve are dropped.
    most_kept: usize,
    slots: StdMutex<HashMap<String, Slot<T>>>,
}

impl<T> Recent<T> {
    pub fn new(ttl: Duration, stale: Duration) -> Self {
        Self {
            ttl,
            stale,
            most_kept: MAX_KEPT,
            slots: StdMutex::default(),
        }
    }

    /// Drops the older answers past `most` of them, for heavy ones.
    pub fn keeping_at_most(mut self, most: usize) -> Self {
        self.most_kept = most;
        self
    }

    /// The answer kept for `key`, else what `ask` brings back. With `refresh`,
    /// Discord is asked again at once, unless it has just failed.
    pub async fn get(
        &self,
        key: &str,
        refresh: bool,
        ask: impl Future<Output = Result<T, DiscordError>>,
    ) -> Result<Arc<T>, DiscordError> {
        let ttl = if refresh { Duration::ZERO } else { self.ttl };
        let slot = self.slot(key);

        let wanted_at = Instant::now();
        let mut slot = slot.lock().await;
        if let Some(known) = slot.known.as_ref()
            && (known.asked_at >= wanted_at || known.asked_at.elapsed() < ttl)
        {
            return Ok(Arc::clone(&known.value));
        }

        if let Some(error) = slot.paused().cloned() {
            return slot.known_or(self.stale, error);
        }

        if let Some(left_at) = slot.left_at {
            sleep(PAUSE_AFTER_LEAVING.saturating_sub(left_at.elapsed())).await;
        }

        let asked_at = Instant::now();
        slot.left_at = Some(asked_at);
        let answer = ask.await;
        slot.left_at = None;
        match answer {
            Ok(value) => {
                let value = Arc::new(value);
                slot.know(Arc::clone(&value), asked_at);
                Ok(value)
            }
            Err(error) => {
                slot.fail(error.clone());
                let known = slot.known_or(self.stale, error.clone());
                if known.is_ok() {
                    tracing::warn!(%error, "Discord indisponible, dernière réponse reprise");
                }
                known
            }
        }
    }

    /// The answer already kept for `key`, without asking or waiting.
    pub fn kept(&self, key: &str) -> Option<Arc<T>> {
        self.kept_and_due(key).map(|(value, _)| value)
    }

    /// Like `kept`, and whether it should be asked again by now.
    pub fn kept_and_due(&self, key: &str) -> Option<(Arc<T>, bool)> {
        let slot = {
            let slots = self.slots.lock_anyway();
            Arc::clone(slots.get(key)?)
        };
        let slot = slot.try_lock().ok()?;
        let known = slot.known.as_ref()?;
        let age = known.asked_at.elapsed();
        let is_due = age >= self.ttl && slot.paused().is_none();
        (age < self.stale).then(|| (Arc::clone(&known.value), is_due))
    }

    /// Keeps what was asked at `asked_at` without holding the answer back
    /// meanwhile, unless a newer one came in between.
    pub async fn renew(&self, key: &str, value: T, asked_at: Instant) {
        let slot = self.slot(key);
        let mut slot = slot.lock().await;
        if slot
            .known
            .as_ref()
            .is_none_or(|known| known.asked_at < asked_at)
        {
            slot.know(Arc::new(value), asked_at);
        }
    }

    /// What was asked aside failed: it isn't due again for a moment.
    pub async fn renewal_failed(&self, key: &str, error: DiscordError) {
        self.slot(key).lock().await.fail(error);
    }

    /// Drops the answer kept for `key`.
    pub fn forget(&self, key: &str) {
        self.slots.lock_anyway().remove(key);
    }

    fn slot(&self, key: &str) -> Slot<T> {
        let mut slots = self.slots.lock_anyway();
        // The key is only copied for a new slot.
        if let Some(slot) = slots.get(key) {
            return Arc::clone(slot);
        }
        if slots.len() > self.most_kept {
            slots.retain(|_, slot| match slot.try_lock() {
                Ok(slot) => {
                    let serves = |known: &Known<T>| known.asked_at.elapsed() < self.stale;
                    slot.known.as_ref().is_some_and(serves) || slot.paused().is_some()
                }
                Err(_) => true,
            });
        }
        Arc::clone(slots.entry(key.to_owned()).or_default())
    }
}
