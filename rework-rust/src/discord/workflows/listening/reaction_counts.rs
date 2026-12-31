//! How many times each emoji is under a message, which Discord doesn't say with a reaction.
//! Counted from the start for a message seen being sent; for an older one, read once and
//! followed from there: read each time, two reactions that come together would both find the
//! total of the two, and a milestone would be passed twice or never.
use std::sync::{Mutex, PoisonError};

use runique::prelude::{HashMap, LazyLock};

use crate::WORKFLOWS;
use discord_shared::{owner, recent_memory::RecentMemory};

#[derive(Clone, Copy, Default)]
struct Count {
    /// What was added since the emoji was first heard of, less what was taken off.
    change: i64,
    /// How many there were just before; `None` while nobody knows.
    before: Option<i64>,
}

#[derive(Default)]
struct Counts {
    is_from_start: bool,
    emojis: HashMap<String, Count>,
}

impl Counts {
    fn of(&mut self, emoji: &str) -> &mut Count {
        let before = self.is_from_start.then_some(0);
        let fresh = Count { change: 0, before };
        self.emojis.entry(emoji.to_string()).or_insert(fresh)
    }
}

#[derive(Default)]
struct Memory {
    messages: RecentMemory<Counts>,
    /// Which time the bot had the module: see [`owner::times_taken`].
    taken: u32,
}

static MEMORY: LazyLock<Mutex<Memory>> = LazyLock::new(Mutex::default);

fn with<T>(message: u64, work: impl FnOnce(&mut Counts) -> T) -> T {
    let mut memory = MEMORY.lock().unwrap_or_else(PoisonError::into_inner);
    let taken = owner::times_taken(WORKFLOWS);
    if memory.taken != taken {
        // The TypeScript bot counted meanwhile.
        *memory = Memory {
            taken,
            ..Memory::default()
        };
    }
    if let Some(counts) = memory.messages.get_mut(message) {
        return work(counts);
    }
    let mut counts = Counts::default();
    let done = work(&mut counts);
    memory.messages.insert(message, counts);
    done
}

/// A message just sent has none. One may have been heard of already.
pub fn begin(message: u64) {
    with(message, |counts| {
        counts.is_from_start = true;
        for count in counts.emojis.values_mut() {
            count.before.get_or_insert(0);
        }
    });
}

/// All were taken off.
pub fn clear(message: u64) {
    with(message, |counts| {
        counts.is_from_start = true;
        counts.emojis.clear();
    });
}

/// Those of this emoji were taken off.
pub fn clear_one(message: u64, emoji: &str) {
    with(message, |counts| {
        *counts.of(emoji) = Count {
            change: 0,
            before: Some(0),
        };
    });
}

/// Counts one more, or one less; gives the change since the emoji was first heard of.
pub fn add(message: u64, emoji: &str, step: i64) -> i64 {
    with(message, |counts| {
        let count = counts.of(emoji);
        count.change += step;
        count.change
    })
}

pub fn change(message: u64, emoji: &str) -> i64 {
    with(message, |counts| counts.of(emoji).change)
}

/// How many there were before the emoji was first heard of.
pub fn before(message: u64, emoji: &str) -> Option<i64> {
    with(message, |counts| counts.of(emoji).before)
}

pub fn learn(message: u64, emoji: &str, before: i64) {
    with(message, |counts| counts.of(emoji).before = Some(before));
}
