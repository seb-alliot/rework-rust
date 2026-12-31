//! How long the bot has been running.
use std::{
    sync::LazyLock,
    time::{Duration, Instant},
};

static STARTED: LazyLock<Instant> = LazyLock::new(Instant::now);

/// Counts from now on: once, when the bot starts.
pub fn begin() {
    LazyLock::force(&STARTED);
}

pub fn so_far() -> Duration {
    STARTED.elapsed()
}
