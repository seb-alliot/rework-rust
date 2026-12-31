//! What the last messages of the members said: once one is changed or removed, Discord doesn't
//! say it. Only kept where an automation listens to one or the other.
use std::sync::{Mutex, MutexGuard, PoisonError};

use runique::prelude::LazyLock;
use twilight_model::channel::Message;

use crate::WORKFLOWS;
use discord_shared::{calls::tag_of, owner, recent_memory::RecentMemory};

#[derive(Clone)]
pub struct Written {
    pub author_id: String,
    pub author_tag: String,
    pub content: String,
}

impl From<&Message> for Written {
    fn from(message: &Message) -> Self {
        Self {
            author_id: message.author.id.to_string(),
            author_tag: tag_of(&message.author),
            content: message.content.clone(),
        }
    }
}

#[derive(Default)]
struct Memory {
    messages: RecentMemory<Written>,
    /// Which time the bot had the module: see [`owner::times_taken`].
    taken: u32,
}

static MEMORY: LazyLock<Mutex<Memory>> = LazyLock::new(Mutex::default);

/// Without the messages the TypeScript bot may have seen change since.
fn memory() -> MutexGuard<'static, Memory> {
    let mut memory = MEMORY.lock().unwrap_or_else(PoisonError::into_inner);
    let taken = owner::times_taken(WORKFLOWS);
    if memory.taken != taken {
        *memory = Memory {
            taken,
            ..Memory::default()
        };
    }
    memory
}

pub fn remember(message: &Message) {
    let id = message.id.get();
    memory().messages.insert(id, Written::from(message));
}

pub fn recall(message_id: u64) -> Option<Written> {
    memory().messages.get(message_id).cloned()
}
