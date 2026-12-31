//! The last messages posted: once one is deleted or edited, Discord doesn't say what it
//! held.
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};

use twilight_model::channel::Message;

use crate::SANCTIONS;
use discord_shared::{calls::tag_of, owner, recent_memory::RecentMemory};

#[derive(Clone)]
pub struct Live {
    pub channel_id: u64,
    pub author_id: u64,
    pub author_tag: String,
    pub content: String,
    pub attachment_count: usize,
}

impl Live {
    pub fn of(message: &Message) -> Self {
        Self {
            channel_id: message.channel_id.get(),
            author_id: message.author.id.get(),
            author_tag: tag_of(&message.author),
            content: message.content.clone(),
            attachment_count: message.attachments.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.content.is_empty() && self.attachment_count == 0
    }
}

#[derive(Default)]
struct Memory {
    messages: RecentMemory<Live>,
    /// Which time the bot had the module: see [`owner::times_taken`].
    taken: u32,
}

static MEMORY: LazyLock<Mutex<Memory>> = LazyLock::new(Mutex::default);

/// Without the messages the TypeScript bot may have seen change since.
fn memory() -> MutexGuard<'static, Memory> {
    let mut memory = MEMORY.lock().unwrap_or_else(PoisonError::into_inner);
    let taken = owner::times_taken(SANCTIONS);
    if memory.taken != taken {
        *memory = Memory {
            taken,
            ..Memory::default()
        };
    }
    memory
}

pub fn remember(message_id: u64, message: Live) {
    memory().messages.insert(message_id, message);
}

pub fn recall(message_id: u64) -> Option<Live> {
    memory().messages.get(message_id).cloned()
}
