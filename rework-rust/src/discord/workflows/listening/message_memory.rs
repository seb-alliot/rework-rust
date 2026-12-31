//! What the last messages of the members said: once one is changed or removed, Discord doesn't
//! say it. Only kept where an automation listens to one or the other.
use std::sync::{Mutex, MutexGuard, PoisonError};

use runique::prelude::LazyLock;
use twilight_model::channel::Message;

use discord_shared::{calls::tag_of, recent_memory::RecentMemory};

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

type Memory = RecentMemory<Written>;

static MEMORY: LazyLock<Mutex<Memory>> = LazyLock::new(Mutex::default);

fn memory() -> MutexGuard<'static, Memory> {
    MEMORY.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn remember(message: &Message) {
    let id = message.id.get();
    memory().insert(id, Written::from(message));
}

pub fn recall(message_id: u64) -> Option<Written> {
    memory().get(message_id).cloned()
}
