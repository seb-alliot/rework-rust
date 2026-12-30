//! How many times something happened lately, over several lengths of time at once.
// Bot: utils/burstTracker.ts.
use std::{
    collections::VecDeque,
    sync::{Mutex, PoisonError},
    time::Instant,
};

use runique::prelude::{Duration, HashMap, LazyLock};

/// Past that many names, those that are quiet are forgotten.
const MOST_KEPT: usize = 10_000;

/// Reached when it happens more than `most` times in `lasts`.
pub struct Window {
    pub most: i32,
    pub lasts: Duration,
}

struct Seen {
    times: VecDeque<Instant>,
    longest: Duration,
}

static SEEN: LazyLock<Mutex<HashMap<String, Seen>>> = LazyLock::new(Mutex::default);

/// Notes that `name` happens, and tells whether it is too much for one of the `windows`.
pub fn is_too_much(name: &str, windows: &[Window]) -> bool {
    let now = Instant::now();
    let longest = windows.iter().map(|window| window.lasts).max();
    let longest = longest.unwrap_or_default();
    let mut seen = SEEN.lock().unwrap_or_else(PoisonError::into_inner);
    if seen.len() > MOST_KEPT {
        seen.retain(|_, seen| {
            let last = seen.times.back();
            last.is_some_and(|last| now.duration_since(*last) < seen.longest)
        });
    }
    let seen = seen.entry(name.to_string()).or_insert_with(|| Seen {
        times: VecDeque::new(),
        longest,
    });
    seen.longest = longest;
    seen.times.retain(|at| now.duration_since(*at) < longest);
    seen.times.push_back(now);
    windows.iter().any(|window| {
        let recent = seen.times.iter();
        let recent = recent.filter(|at| now.duration_since(**at) < window.lasts);
        i32::try_from(recent.count()).is_ok_and(|count| count > window.most)
    })
}
