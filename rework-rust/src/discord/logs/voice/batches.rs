//! The moves close together are judged at once, when it is calm again: Discord writes in
//! the audit log a little after, and judged one by one they would take each other's.
use std::{
    collections::hash_map::Entry,
    sync::{Mutex, MutexGuard, PoisonError},
};

use runique::{
    prelude::*,
    tokio::{
        sync::oneshot,
        time::{Instant, sleep_until},
    },
};

use super::attribution;
use base_bot::told::voice_intents::VoiceAct;

const CALM: Duration = Duration::from_secs(3);
const LONGEST: Duration = Duration::from_secs(10);

/// A server, and what was done there.
type Key = (u64, u16);

struct Batch {
    begun_at: Instant,
    last_at: Instant,
    /// The channel each one was moved to, and who waits for the answer.
    asked: Vec<(Option<u64>, oneshot::Sender<Option<u64>>)>,
}

static BATCHES: LazyLock<Mutex<HashMap<Key, Batch>>> = LazyLock::new(Mutex::default);

fn batches() -> MutexGuard<'static, HashMap<Key, Batch>> {
    BATCHES.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Who moved a member to the channel `to`, or disconnected them: `None` when nothing says
/// it for sure.
pub async fn who(guild: u64, act: VoiceAct, to: Option<u64>) -> Option<u64> {
    let key = (guild, attribution::number(act));
    let (answer, coming) = oneshot::channel();
    // The first one judges for all those who join it.
    if join(key, to, answer) {
        let batch = closed(key).await?;
        let (channels, waiting): (Vec<_>, Vec<_>) = batch.asked.into_iter().unzip();
        let authors = attribution::judge(guild, act, &channels).await;
        for (waiting, author) in waiting.into_iter().zip(authors) {
            // It may no longer be waited for.
            let _ = waiting.send(author);
        }
    }
    coming.await.ok()?
}

/// Whether it begins a batch.
fn join(key: Key, to: Option<u64>, answer: oneshot::Sender<Option<u64>>) -> bool {
    let now = Instant::now();
    match batches().entry(key) {
        Entry::Occupied(mut batch) => {
            let batch = batch.get_mut();
            batch.last_at = now;
            batch.asked.push((to, answer));
            false
        }
        Entry::Vacant(free) => {
            free.insert(Batch {
                begun_at: now,
                last_at: now,
                asked: vec![(to, answer)],
            });
            true
        }
    }
}

/// The batch, once nothing joined it for a while.
async fn closed(key: Key) -> Option<Batch> {
    loop {
        let end = {
            let mut batches = batches();
            let batch = batches.get(&key)?;
            let end = Ord::min(batch.last_at + CALM, batch.begun_at + LONGEST);
            if end <= Instant::now() {
                return batches.remove(&key);
            }
            end
        };
        sleep_until(end).await;
    }
}
