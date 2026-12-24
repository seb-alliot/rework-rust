//! Discord's answers, kept for a moment: it limits how often it can be asked.
use std::{
    collections::HashMap,
    sync::{Arc, Mutex as StdMutex, PoisonError},
    time::{Duration, Instant},
};

use runique::{prelude::tracing, tokio::sync::Mutex};

use crate::discord::DiscordError;

/// How long an older answer still serves when Discord doesn't give a new one.
pub const STALE_TTL: Duration = Duration::from_secs(600);
/// Past this many answers, those too old to serve are dropped.
const MAX_KEPT: usize = 500;

struct Known<T> {
    value: Arc<T>,
    asked_at: Instant,
}

/// Locked while Discord is asked: simultaneous requests share one answer.
type Slot<T> = Arc<Mutex<Option<Known<T>>>>;

pub struct Recent<T> {
    /// How long an answer serves without asking again.
    ttl: Duration,
    /// How long it still serves when Discord doesn't answer.
    stale: Duration,
    slots: StdMutex<HashMap<String, Slot<T>>>,
}

impl<T> Recent<T> {
    pub fn new(ttl: Duration, stale: Duration) -> Self {
        Self {
            ttl,
            stale,
            slots: StdMutex::default(),
        }
    }

    /// The answer kept for `key`, else what `ask` brings back. With `refresh`,
    /// Discord is asked again at once.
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
        if let Some(known) = slot.as_ref()
            && (known.asked_at >= wanted_at || known.asked_at.elapsed() < ttl)
        {
            return Ok(Arc::clone(&known.value));
        }

        let asked_at = Instant::now();
        match ask.await {
            Ok(value) => {
                let value = Arc::new(value);
                *slot = Some(Known {
                    value: Arc::clone(&value),
                    asked_at,
                });
                Ok(value)
            }
            Err(error) => match slot.as_ref() {
                Some(known) if known.asked_at.elapsed() < self.stale => {
                    tracing::warn!(%error, "Discord indisponible, dernière réponse reprise");
                    Ok(Arc::clone(&known.value))
                }
                _ => Err(error),
            },
        }
    }

    /// The answer already kept for `key`, without asking or waiting.
    pub fn kept(&self, key: &str) -> Option<Arc<T>> {
        self.kept_and_due(key).map(|(value, _)| value)
    }

    /// Like `kept`, and whether it should be asked again by now.
    pub fn kept_and_due(&self, key: &str) -> Option<(Arc<T>, bool)> {
        let slot = {
            let slots = self.slots.lock().unwrap_or_else(PoisonError::into_inner);
            Arc::clone(slots.get(key)?)
        };
        let known = slot.try_lock().ok()?;
        let known = known.as_ref()?;
        let age = known.asked_at.elapsed();
        (age < self.stale).then(|| (Arc::clone(&known.value), age >= self.ttl))
    }

    /// Keeps what was asked at `asked_at` without holding the answer back
    /// meanwhile, unless a newer one came in between.
    pub async fn renew(&self, key: &str, value: T, asked_at: Instant) {
        let slot = self.slot(key);
        let mut slot = slot.lock().await;
        if slot.as_ref().is_none_or(|known| known.asked_at < asked_at) {
            let value = Arc::new(value);
            *slot = Some(Known { value, asked_at });
        }
    }

    fn slot(&self, key: &str) -> Slot<T> {
        let mut slots = self.slots.lock().unwrap_or_else(PoisonError::into_inner);
        // The key is only copied for a new slot.
        if let Some(slot) = slots.get(key) {
            return Arc::clone(slot);
        }
        if slots.len() > MAX_KEPT {
            slots.retain(|_, slot| match slot.try_lock() {
                Ok(known) => known
                    .as_ref()
                    .is_some_and(|known| known.asked_at.elapsed() < self.stale),
                Err(_) => true,
            });
        }
        Arc::clone(slots.entry(key.to_owned()).or_default())
    }
}
