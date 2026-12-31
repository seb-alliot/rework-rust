//! One click at a time: a second one doesn't start the automations again while they run.
use std::{
    sync::{
        Mutex, MutexGuard, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
    time::Instant,
};

use runique::prelude::{Duration, HashMap, LazyLock, tokio, tracing};

use crate::launching::Run;

/// Past it, the run is believed stuck: the member may click again.
const LONGEST_HELD: Duration = Duration::from_secs(120);

/// The clicks under way, by name.
static UNDER_WAY: LazyLock<Mutex<HashMap<String, Held>>> = LazyLock::new(Mutex::default);

struct Held {
    token: u64,
    until: Instant,
}

pub(super) enum Clicked {
    Ended(Vec<Run>),
    /// Still running, nobody waits for it any more.
    Pending,
    /// The click before it isn't over.
    Busy,
}

/// The right to run, given back when it is dropped.
struct Turn {
    name: String,
    token: u64,
}

impl Turn {
    fn take(name: String) -> Option<Self> {
        static TOKENS: AtomicU64 = AtomicU64::new(0);

        let mut under_way = under_way();
        let now = Instant::now();
        if under_way.get(&name).is_some_and(|held| now < held.until) {
            return None;
        }
        let token = TOKENS.fetch_add(1, Ordering::Relaxed);
        let until = now + LONGEST_HELD;
        under_way.insert(name.clone(), Held { token, until });
        Some(Self { name, token })
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        let mut under_way = under_way();
        // A stuck run that ends late leaves the turn of the one that took its place.
        let is_own = under_way
            .get(&self.name)
            .is_some_and(|held| held.token == self.token);
        if is_own {
            under_way.remove(&self.name);
        }
    }
}

fn under_way() -> MutexGuard<'static, HashMap<String, Held>> {
    UNDER_WAY.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Does `work` unless `name` is under way, and waits for it for `longest` at the most: it
/// then goes on by itself, and keeps its turn until it really ends.
pub(super) async fn run_once(
    name: String,
    work: impl Future<Output = Vec<Run>> + Send + 'static,
    longest: Duration,
) -> Clicked {
    let Some(turn) = Turn::take(name) else {
        return Clicked::Busy;
    };
    let run = tokio::spawn(async move {
        let _turn = turn;
        work.await
    });
    match tokio::time::timeout(longest, run).await {
        Ok(Ok(runs)) => Clicked::Ended(runs),
        Ok(Err(error)) => {
            tracing::error!(%error, "clic sur un bouton d'automatisation interrompu");
            Clicked::Ended(vec![Run::Failed])
        }
        Err(_) => Clicked::Pending,
    }
}
