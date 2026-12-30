//! Stops asking Discord once it refuses: an address that keeps being refused gets banned.
//! Three failures in a row close it for an hour, then two, then four, up to a day.
use std::{
    sync::{Mutex, MutexGuard, PoisonError},
    time::Instant,
};

use runique::prelude::{Duration, tracing};

use base_discord::DiscordError;

const MOST_FAILURES: u32 = 3;
const FIRST_PAUSE: Duration = Duration::from_secs(3600);
const LONGEST_PAUSE: Duration = Duration::from_secs(24 * 3600);

struct Breaker {
    failures: u32,
    closed_until: Option<Instant>,
    next_pause: Duration,
}

static BREAKER: Mutex<Breaker> = Mutex::new(Breaker {
    failures: 0,
    closed_until: None,
    next_pause: FIRST_PAUSE,
});

fn breaker() -> MutexGuard<'static, Breaker> {
    BREAKER.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether Discord may be asked.
pub(super) fn is_open() -> bool {
    let closed_until = breaker().closed_until;
    closed_until.is_none_or(|until| until <= Instant::now())
}

pub(super) fn note_success() {
    let mut breaker = breaker();
    breaker.failures = 0;
    breaker.next_pause = FIRST_PAUSE;
}

pub(super) fn note_failure(error: &DiscordError) {
    let mut breaker = breaker();
    breaker.failures += 1;
    if breaker.failures < MOST_FAILURES {
        return;
    }
    let pause = breaker.next_pause;
    let minutes = pause.as_secs() / 60;
    tracing::warn!(%error, minutes, "provenances : Discord n'est plus interrogé");
    breaker.failures = 0;
    breaker.closed_until = Some(Instant::now() + pause);
    breaker.next_pause = Ord::min(pause * 2, LONGEST_PAUSE);
}
