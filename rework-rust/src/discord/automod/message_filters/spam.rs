//! Members who write too fast.
use std::{
    collections::VecDeque,
    sync::{LazyLock, Mutex, PoisonError},
    time::Instant,
};

use runique::prelude::{Duration, HashMap};

/// Past this many members, those who went silent are forgotten.
const MOST_KEPT: usize = 5000;

struct Writer {
    sent: VecDeque<Instant>,
    window: Duration,
}

impl Writer {
    fn forget_old(&mut self) {
        while self
            .sent
            .front()
            .is_some_and(|at| at.elapsed() >= self.window)
        {
            self.sent.pop_front();
        }
    }
}

static WRITERS: LazyLock<Mutex<HashMap<String, Writer>>> = LazyLock::new(Mutex::default);

/// Counts a message of the member; tells whether it is one too many.
pub fn is_too_fast(guild_id: &str, user_id: &str, most: i32, seconds: i32) -> bool {
    let window = Duration::from_secs(u64::try_from(seconds).unwrap_or(0));
    let mut writers = WRITERS.lock().unwrap_or_else(PoisonError::into_inner);
    if writers.len() >= MOST_KEPT {
        writers.retain(|_, writer| {
            writer.forget_old();
            !writer.sent.is_empty()
        });
    }
    let writer = writers
        .entry(format!("{guild_id}:{user_id}"))
        .or_insert_with(|| Writer {
            sent: VecDeque::new(),
            window,
        });
    writer.window = window;
    writer.forget_old();
    writer.sent.push_back(Instant::now());
    writer.sent.len() > usize::try_from(most).unwrap_or(0)
}
