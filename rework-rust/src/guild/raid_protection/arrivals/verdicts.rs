//! The verdict on each arrival, kept for all those who ask for it.
use std::{
    collections::HashMap,
    sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use runique::tokio::sync::OnceCell;

/// Longer than the welcome waits for an answer: asked again, the same arrival must not be
/// checked nor counted twice.
const KEPT: Duration = Duration::from_secs(600);
/// A departure that comes later has nothing to do with the arrival.
const LEAVES_WITHIN: Duration = Duration::from_secs(60);
/// The two bots may not read the instant to the same millisecond.
const SAME_WITHIN_MS: i64 = 1000;

/// Whether the member stays, once it is known.
type Verdict = Arc<OnceCell<bool>>;

struct Arrival {
    /// `None` when Discord doesn't say it.
    joined_ms: Option<i64>,
    verdict: Verdict,
    since: Instant,
}

impl Arrival {
    /// Whether it is this one, or one before it. Who was kicked and comes back at once
    /// arrives again, and is checked again.
    fn is_as_late_as(&self, joined_ms: Option<i64>) -> bool {
        match (self.joined_ms, joined_ms) {
            (Some(known), Some(asked)) => asked < known + SAME_WITHIN_MS,
            _ => true,
        }
    }
}

/// The last arrival of each member, by server and member.
type Arrivals = HashMap<(String, String), Arrival>;

static ARRIVALS: LazyLock<Mutex<Arrivals>> = LazyLock::new(Mutex::default);

fn arrivals() -> MutexGuard<'static, Arrivals> {
    ARRIVALS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The verdict on this arrival, for the caller to give when nobody did.
pub(super) fn of(guild_id: &str, user_id: &str, joined_ms: Option<i64>) -> Verdict {
    let key = (guild_id.to_string(), user_id.to_string());
    let mut arrivals = arrivals();
    arrivals.retain(|_, arrival| arrival.since.elapsed() < KEPT);
    if let Some(known) = arrivals.get(&key)
        && known.is_as_late_as(joined_ms)
    {
        return Arc::clone(&known.verdict);
    }
    let verdict = Verdict::default();
    let arrival = Arrival {
        joined_ms,
        verdict: Arc::clone(&verdict),
        since: Instant::now(),
    };
    arrivals.insert(key, arrival);
    verdict
}

/// Whether who arrived at this instant was let in, the checks under way being waited for;
/// `None` when nobody checked them.
pub async fn on(guild_id: &str, user_id: &str, joined_ms: Option<i64>) -> Option<bool> {
    let verdict = {
        let arrivals = arrivals();
        let known = arrivals.get(&(guild_id.to_string(), user_id.to_string()))?;
        known
            .is_as_late_as(joined_ms)
            .then(|| Arc::clone(&known.verdict))?
    };
    settled(&verdict).await
}

/// Whether who leaves was just turned away: nobody says goodbye to them. The departure may
/// come during the checks, which cause it.
pub async fn was_refused(guild_id: &str, user_id: &str) -> bool {
    let verdict = {
        let arrivals = arrivals();
        let known = arrivals.get(&(guild_id.to_string(), user_id.to_string()));
        let known = known.filter(|known| known.since.elapsed() < LEAVES_WITHIN);
        known.map(|known| Arc::clone(&known.verdict))
    };
    match verdict {
        Some(verdict) => settled(&verdict).await == Some(false),
        None => false,
    }
}

/// Waits for who is checking; begins nothing.
async fn settled(verdict: &OnceCell<bool>) -> Option<bool> {
    let known = verdict.get_or_try_init(|| async { Err::<bool, ()>(()) });
    known.await.ok().copied()
}
