//! How AegisAI is doing: left alone for a while after too many failures in a row, and how
//! fast it answers, which the queue follows.
use std::{
    collections::VecDeque,
    sync::{Mutex, MutexGuard, PoisonError},
};

use reqwest::StatusCode;
use runique::prelude::{
    Duration, LazyLock, Utc,
    serde_json::{Value, json},
    tracing,
};

use super::is_set;

const FAILURES: u32 = 5;
const LEFT_ALONE: Duration = Duration::from_secs(30);
/// How many answers the usual times are read from.
const SAMPLES: usize = 200;
const MOST_IN_WINDOW: usize = 10_000;

#[derive(Default)]
struct Health {
    failures_in_a_row: u32,
    /// In milliseconds, 0 for never.
    left_alone_until: i64,
    latencies: VecDeque<u64>,
    requests: u64,
    failures: u64,
    /// Whether the last score asked for never came.
    has_failed_last: bool,
    /// Since the queue last looked.
    window: Vec<u64>,
    overloads: u32,
}

static HEALTH: LazyLock<Mutex<Health>> = LazyLock::new(Mutex::default);

fn health() -> MutexGuard<'static, Health> {
    HEALTH.lock().unwrap_or_else(PoisonError::into_inner)
}

fn now() -> i64 {
    Utc::now().timestamp_millis()
}

fn millis(time: Duration) -> u64 {
    u64::try_from(time.as_millis()).unwrap_or(u64::MAX)
}

impl Health {
    fn time(&mut self, took: Duration) {
        let took = millis(took);
        self.latencies.push_back(took);
        if self.latencies.len() > SAMPLES {
            self.latencies.pop_front();
        }
        if self.window.len() < MOST_IN_WINDOW {
            self.window.push(took);
        }
    }

    fn fail(&mut self) {
        self.has_failed_last = true;
        self.failures += 1;
        self.failures_in_a_row += 1;
        if self.failures_in_a_row >= FAILURES {
            self.failures_in_a_row = 0;
            self.left_alone_until = now().saturating_add(millis(LEFT_ALONE).cast_signed());
            let seconds = LEFT_ALONE.as_secs();
            tracing::warn!(seconds, "AegisAI en échec répété : appels suspendus");
        }
    }
}

/// Whether AegisAI would be asked now.
pub fn is_available() -> bool {
    is_set() && now() >= health().left_alone_until
}

/// The same, the last score having come.
pub fn is_healthy() -> bool {
    is_available() && !health().has_failed_last
}

/// How long it is still left alone.
pub fn retry_in() -> Duration {
    let left = health().left_alone_until.saturating_sub(now());
    Duration::from_millis(u64::try_from(left).unwrap_or(0))
}

pub(super) fn count_request() {
    health().requests += 1;
}

/// An answer that can't be read is a failure of AegisAI.
pub(super) fn answered(took: Duration, is_readable: bool) {
    let mut health = health();
    health.time(took);
    health.failures_in_a_row = 0;
    health.has_failed_last = false;
    if !is_readable {
        health.fail();
    }
}

/// A 4xx says that the request is wrong, not that AegisAI is down; but a key refused will
/// be for all the next ones.
pub(super) fn refused(took: Duration, status: StatusCode) {
    let mut health = health();
    health.time(took);
    let is_overloaded = status.is_server_error() || status == StatusCode::TOO_MANY_REQUESTS;
    if is_overloaded {
        health.overloads += 1;
    }
    if is_overloaded || matches!(status, StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN) {
        health.fail();
    }
}

pub(super) fn unreachable(is_late: bool) {
    let mut health = health();
    if is_late {
        health.overloads += 1;
    }
    health.fail();
}

/// How AegisAI answered since the last look.
pub struct Window {
    /// Half of the answers came within this many milliseconds; `None` without any.
    pub usual_ms: Option<u64>,
    pub is_overloaded: bool,
}

/// Looks, and starts another window.
pub fn take_window() -> Window {
    let mut health = health();
    let mut times = std::mem::take(&mut health.window);
    times.sort_unstable();
    Window {
        usual_ms: times.get(times.len() / 2).copied(),
        is_overloaded: std::mem::take(&mut health.overloads) > 0,
    }
}

/// As the page of AegisAI shows it.
pub fn status() -> Value {
    let is_set = is_set();
    let health = health();
    let mut times: Vec<u64> = health.latencies.iter().copied().collect();
    times.sort_unstable();
    let is_open = now() < health.left_alone_until;
    json!({
        "configured": is_set,
        "circuit": if is_open { "open" } else { "closed" },
        "openUntil": is_open.then_some(health.left_alone_until),
        "consecutiveFailures": health.failures_in_a_row,
        "latencyP50Ms": times.get(times.len() / 2),
        "latencyP95Ms": times.get(times.len() * 95 / 100),
        "requests": health.requests,
        "failures": health.failures,
    })
}
