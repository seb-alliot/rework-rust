//! The last messages, for what happens to them after: whether a reaction is their first, or
//! a change their first. Of an older one nothing is known, and nothing is counted.
use std::sync::{Mutex, MutexGuard, PoisonError};

use runique::prelude::LazyLock;

use crate::{ANALYTICS, waiting::Moment};
use discord_shared::{owner, recent_memory::RecentMemory};

/// The member who wrote a message, and when.
#[derive(Clone, Copy)]
pub(super) struct Written {
    pub author: u64,
    pub moment: Moment,
}

struct Known {
    written: Written,
    reactions: i32,
    /// Its first reaction was counted, even taken off since.
    had_reaction: bool,
    is_edited: bool,
}

struct Memory {
    messages: RecentMemory<Known>,
    /// Which time the bot had the module: see [`owner::times_taken`].
    taken: u32,
}

static MEMORY: LazyLock<Mutex<Memory>> = LazyLock::new(|| {
    Mutex::new(Memory {
        messages: RecentMemory::default(),
        taken: 0,
    })
});

/// Without the messages the TypeScript bot may have followed since.
fn memory() -> MutexGuard<'static, Memory> {
    let mut memory = MEMORY.lock().unwrap_or_else(PoisonError::into_inner);
    let taken = owner::times_taken(ANALYTICS);
    if memory.taken != taken {
        *memory = Memory {
            messages: RecentMemory::default(),
            taken,
        };
    }
    memory
}

pub(super) fn remember(message_id: u64, written: Written) {
    let known = Known {
        written,
        reactions: 0,
        had_reaction: false,
        is_edited: false,
    };
    memory().messages.insert(message_id, known);
}

/// Counts one more reaction, and gives who wrote the message when it is its first.
pub(super) fn add_reaction(message_id: u64) -> Option<Written> {
    let mut memory = memory();
    let known = memory.messages.get_mut(message_id)?;
    known.reactions += 1;
    let is_first = known.reactions == 1 && !known.had_reaction;
    is_first.then_some(known.written)
}

/// The first reaction was counted: another won't be.
pub(super) fn mark_reaction(message_id: u64) {
    if let Some(known) = memory().messages.get_mut(message_id) {
        known.had_reaction = true;
    }
}

pub(super) fn take_off_reaction(message_id: u64) {
    if let Some(known) = memory().messages.get_mut(message_id) {
        known.reactions = Ord::max(known.reactions - 1, 0);
    }
}

pub(super) fn take_off_all(message_id: u64) {
    if let Some(known) = memory().messages.get_mut(message_id) {
        known.reactions = 0;
    }
}

/// Who wrote the message, the first time it is changed.
pub(super) fn first_edit(message_id: u64) -> Option<Written> {
    let mut memory = memory();
    let known = memory.messages.get_mut(message_id)?;
    let is_first = !known.is_edited;
    known.is_edited = true;
    is_first.then_some(known.written)
}
