//! Who writes in a channel lately, and which channels were slowed down.
use std::{
    collections::VecDeque,
    sync::{LazyLock, Mutex, MutexGuard, PoisonError},
    time::Instant,
};

use runique::prelude::{Duration, HashMap};

use super::Why;

/// Past this many channels, those gone quiet are forgotten.
const MOST_CHANNELS: usize = 1000;

/// What happened in a channel within `window`: each time, whose doing.
struct Lately {
    window: Duration,
    acts: VecDeque<(Instant, String)>,
}

impl Lately {
    fn forget_old(&mut self) {
        while self
            .acts
            .front()
            .is_some_and(|(at, _)| at.elapsed() >= self.window)
        {
            self.acts.pop_front();
        }
    }
}

#[derive(Default)]
struct Known {
    lately: HashMap<(Why, String), Lately>,
    slowed_until: HashMap<(Why, String), Instant>,
}

static KNOWN: LazyLock<Mutex<Known>> = LazyLock::new(Mutex::default);

fn known() -> MutexGuard<'static, Known> {
    KNOWN.lock().unwrap_or_else(PoisonError::into_inner)
}

pub struct Activity {
    pub count: usize,
    /// Each once, the first to write first.
    pub user_ids: Vec<String>,
}

/// Counts what the member just did, with what the channel saw within `window`.
pub fn note(why: Why, channel_id: &str, user_id: &str, window: Duration) -> Activity {
    let mut known = known();
    if known.lately.len() >= MOST_CHANNELS {
        known.lately.retain(|_, lately| {
            lately.forget_old();
            !lately.acts.is_empty()
        });
    }
    let lately = known
        .lately
        .entry((why, channel_id.to_string()))
        .or_insert_with(|| Lately {
            window,
            acts: VecDeque::new(),
        });
    lately.window = window;
    lately.forget_old();
    lately.acts.push_back((Instant::now(), user_id.to_string()));
    let mut user_ids: Vec<String> = Vec::new();
    for (_, id) in &lately.acts {
        if !user_ids.contains(id) {
            user_ids.push(id.clone());
        }
    }
    Activity {
        count: lately.acts.len(),
        user_ids,
    }
}

pub fn is_slowed(why: Why, channel_id: &str) -> bool {
    let place = (why, channel_id.to_string());
    let until = known().slowed_until.get(&place).copied();
    until.is_some_and(|until| until > Instant::now())
}

/// Takes the channel for `lasts`, before Discord is asked anything: of two messages at
/// once, only one slows it down. `false` when it was taken already.
pub fn take(why: Why, channel_id: &str, lasts: Duration) -> bool {
    let now = Instant::now();
    let mut known = known();
    known.slowed_until.retain(|_, until| *until > now);
    let place = (why, channel_id.to_string());
    if known.slowed_until.contains_key(&place) {
        return false;
    }
    known.slowed_until.insert(place, now + lasts);
    true
}

/// The channel couldn't be slowed down.
pub fn give_back(why: Why, channel_id: &str) {
    known().slowed_until.remove(&(why, channel_id.to_string()));
}

/// Once slowed down, what led to it doesn't count again.
pub fn start_over(why: Why, channel_id: &str) {
    known().lately.remove(&(why, channel_id.to_string()));
}
