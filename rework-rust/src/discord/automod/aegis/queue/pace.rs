//! How many messages are scored at once: one more while AegisAI answers fast and some
//! wait, half as soon as it slows down. The more it can take, the more it is given.
use std::sync::atomic::{AtomicUsize, Ordering};

use runique::prelude::{Duration, LazyLock, tokio, tracing};

use super::depth;
use crate::aegis::api::{Window, positive, take_window};

const EVERY: Duration = Duration::from_secs(5);

static MOST: LazyLock<usize> =
    LazyLock::new(|| usize::try_from(positive("AEGISAI_MAX_CONCURRENCY", 32)).unwrap_or(32));
/// Under it, AegisAI can take one more.
static WANTED_MS: LazyLock<u64> = LazyLock::new(|| positive("AEGISAI_TARGET_LATENCY_MS", 300));
static PLACES: LazyLock<AtomicUsize> = LazyLock::new(|| {
    let places = usize::try_from(positive("AEGISAI_CONCURRENCY", 2)).unwrap_or(2);
    AtomicUsize::new(places)
});

pub fn places() -> usize {
    PLACES.load(Ordering::Relaxed)
}

pub async fn follow() {
    loop {
        tokio::time::sleep(EVERY).await;
        let now = places();
        let next = after(now, &take_window(), depth());
        if next != now {
            tracing::debug!(now, next, "analyses AegisAI en parallèle");
            PLACES.store(next, Ordering::Relaxed);
        }
    }
}

fn after(now: usize, window: &Window, waiting: usize) -> usize {
    let usual = window.usual_ms;
    if window.is_overloaded || usual.is_some_and(|usual| usual > *WANTED_MS * 2) {
        return Ord::max(1, now / 2);
    }
    match usual {
        Some(usual) if usual > *WANTED_MS => Ord::max(1, now - 1),
        Some(_) if waiting > 0 => Ord::min(*MOST, now + 1),
        _ => Ord::min(*MOST, now),
    }
}
