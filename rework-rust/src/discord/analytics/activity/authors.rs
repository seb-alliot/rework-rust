//! Who wrote the messages people react to. Discord says it when a reaction is added, not
//! when it is taken off, and never says whether it was a bot.
use std::sync::{Mutex, MutexGuard, PoisonError};

use runique::prelude::LazyLock;

use discord_shared::recent_memory::RecentMemory;

#[derive(Clone, Copy)]
pub struct Author {
    /// `None` when Discord doesn't say it: a webhook.
    pub id: Option<u64>,
    pub is_bot: bool,
}

static KNOWN: LazyLock<Mutex<RecentMemory<Author>>> =
    LazyLock::new(|| Mutex::new(RecentMemory::default()));

fn known() -> MutexGuard<'static, RecentMemory<Author>> {
    KNOWN.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn remember(message_id: u64, author: Author) {
    known().insert(message_id, author);
}

pub fn of(message_id: u64) -> Option<Author> {
    known().get(message_id).copied()
}
