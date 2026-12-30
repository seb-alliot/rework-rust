//! What Discord says, read in Redis first: the page shows the last answer known, and a
//! task asks Discord again behind it, at the pace Discord sets. Only what somebody looks
//! at is asked again.
//!
//! Neither the access of a member nor what an action checks is read here: they need
//! Discord as it is now.
use std::{
    collections::HashMap,
    sync::{
        Arc, LazyLock, Mutex as StdMutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use runique::prelude::{
    AEngine, Deserialize, Serialize, Utc,
    tokio::{self, sync::Mutex},
    tracing,
};
use serde::de::DeserializeOwned;

use crate::shared_with_bot::{keep, kept_as};
use base_discord::{DiscordError, requests::pace::patiently};

/// How long Discord isn't asked again after a failure: too many refusals close it to the
/// whole bot.
const PAUSE_AFTER_FAILURE: Duration = Duration::from_secs(10);
/// How many questions are remembered before those nobody asks are dropped.
const MOST_SLOTS: usize = 500;

/// How long the answers to one question serve.
pub struct FromDiscord {
    /// Past it, Discord is asked again behind the page.
    pub fresh: Duration,
    /// Past it, the answer isn't shown any more: the page waits for a new one.
    pub shown: Duration,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Kept<T> {
    /// In milliseconds.
    asked_at: i64,
    value: T,
}

struct Failed {
    error: DiscordError,
    at: Instant,
}

#[derive(Default)]
struct Slot {
    /// Locked while a page waits for Discord: those that come meanwhile share its answer.
    /// Holds the last failure.
    failed: Mutex<Option<Failed>>,
    /// A task is asking again.
    is_renewing: AtomicBool,
}

static SLOTS: LazyLock<StdMutex<HashMap<String, Arc<Slot>>>> = LazyLock::new(StdMutex::default);

fn slot(key: &str) -> Arc<Slot> {
    let mut slots = SLOTS.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(slot) = slots.get(key) {
        return Arc::clone(slot);
    }
    if slots.len() >= MOST_SLOTS {
        slots.retain(|_, slot| Arc::strong_count(slot) > 1);
    }
    Arc::clone(slots.entry(key.to_owned()).or_default())
}

/// The turn of the task that asks again, given back however it ends.
struct Renewal(Arc<Slot>);

impl Renewal {
    fn take(slot: Arc<Slot>) -> Option<Self> {
        let is_taken = slot.is_renewing.swap(true, Ordering::AcqRel);
        (!is_taken).then(|| Self(slot))
    }
}

impl Drop for Renewal {
    fn drop(&mut self) {
        self.0.is_renewing.store(false, Ordering::Release);
    }
}

impl FromDiscord {
    /// The answer kept under `key`, else what `ask` brings back. A key of a server,
    /// `guild:<id>:…`, is emptied by the writes of the dashboard on it.
    pub async fn read<T, F>(
        &self,
        engine: &AEngine,
        key: String,
        ask: impl Fn() -> F + Send + 'static,
    ) -> Result<T, DiscordError>
    where
        T: Serialize + DeserializeOwned + Send + Sync + 'static,
        F: Future<Output = Result<T, DiscordError>> + Send + 'static,
    {
        if let Some(kept) = kept_as::<Kept<T>>(engine, &key).await {
            if self.is_due(kept.asked_at) {
                self.renew(engine, key, ask);
            }
            return Ok(kept.value);
        }

        let slot = slot(&key);
        let mut failed = slot.failed.lock().await;
        // Whoever was before in the queue may have brought it.
        if let Some(kept) = kept_as::<Kept<T>>(engine, &key).await {
            return Ok(kept.value);
        }
        if let Some(failed) = failed.as_ref()
            && failed.at.elapsed() < PAUSE_AFTER_FAILURE
        {
            return Err(failed.error.clone());
        }
        match ask().await {
            Ok(value) => {
                *failed = None;
                Ok(self.keep(engine, &key, value).await)
            }
            Err(error) => {
                let at = Instant::now();
                *failed = Some(Failed {
                    error: error.clone(),
                    at,
                });
                // Too many questions: the next page finds what the task brings back.
                if matches!(error, DiscordError::Unavailable(_)) {
                    self.renew(engine, key, ask);
                }
                Err(error)
            }
        }
    }

    fn is_due(&self, asked_at: i64) -> bool {
        let age = Utc::now().timestamp_millis().saturating_sub(asked_at);
        u128::try_from(age).is_ok_and(|age| age >= self.fresh.as_millis())
    }

    async fn keep<T: Serialize>(&self, engine: &AEngine, key: &str, value: T) -> T {
        let asked_at = Utc::now().timestamp_millis();
        let kept = Kept { asked_at, value };
        keep(engine, key, &kept, self.shown.as_secs()).await;
        kept.value
    }

    /// Asks Discord again without making anyone wait, once at a time for each key.
    fn renew<T, F>(&self, engine: &AEngine, key: String, ask: impl Fn() -> F + Send + 'static)
    where
        T: Serialize + Send + Sync + 'static,
        F: Future<Output = Result<T, DiscordError>> + Send + 'static,
    {
        let Some(turn) = Renewal::take(slot(&key)) else {
            return;
        };
        let engine = engine.clone();
        let Self { fresh, shown } = *self;
        tokio::spawn(async move {
            match patiently(ask()).await {
                Ok(value) => {
                    Self { fresh, shown }.keep(&engine, &key, value).await;
                }
                Err(error) => {
                    tracing::warn!(%error, key, "Discord non relu, dernière réponse gardée");
                    // The turn is kept meanwhile: the next pages don't ask at once.
                    tokio::time::sleep(PAUSE_AFTER_FAILURE).await;
                }
            }
            drop(turn);
        });
    }
}
