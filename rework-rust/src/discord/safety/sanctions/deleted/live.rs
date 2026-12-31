//! The last messages posted: once one is deleted or edited, Discord doesn't say what it
//! held.
use std::sync::{LazyLock, Mutex, MutexGuard};

use twilight_model::channel::Message;

use base_locks::LockAnyway;
use discord_shared::{messages::recent_memory::RecentMemory, sending::calls::tag_of};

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

type Memory = RecentMemory<Live>;

static MEMORY: LazyLock<Mutex<Memory>> = LazyLock::new(Mutex::default);

fn memory() -> MutexGuard<'static, Memory> {
    MEMORY.lock_anyway()
}

pub fn remember(message_id: u64, message: Live) {
    memory().insert(message_id, message);
}

pub fn recall(message_id: u64) -> Option<Live> {
    memory().get(message_id).cloned()
}
