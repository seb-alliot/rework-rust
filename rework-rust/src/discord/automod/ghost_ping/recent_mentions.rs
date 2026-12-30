//! The last messages that mention somebody, for when they go: Discord then only gives their
//! number. The TypeScript bot kept the last forty of each channel for half an hour; here
//! only those with a mention are, on the servers that watch for it.
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use runique::{chrono::TimeDelta, prelude::LazyLock};
use twilight_model::channel::Message;

use base_database::db::now;
use base_writing::{format::created_at_of_id, sent_values::cut_text};
use discord_shared::{calls::tag_of, owner, recent_memory::RecentMemory};

use crate::AUTOMOD;

/// In each of the two halves of the memory, all servers together.
const MOST_KEPT: usize = 10_000;
/// What a field of the journals holds.
const LONGEST_CONTENT: usize = 1024;

/// Whom a message mentions, without its author nor the bots.
#[derive(Clone, Default)]
pub struct Targets {
    /// The number and the name of each.
    pub users: Vec<(String, String)>,
    pub role_ids: Vec<String>,
    pub everyone: bool,
}

impl Targets {
    pub fn is_empty(&self) -> bool {
        self.users.is_empty() && self.role_ids.is_empty() && !self.everyone
    }

    /// Those that `left` doesn't have.
    pub fn without(&self, left: &Self) -> Self {
        let mut gone = self.clone();
        gone.users
            .retain(|(id, _)| !left.users.iter().any(|(other, _)| other == id));
        gone.role_ids.retain(|id| !left.role_ids.contains(id));
        gone.everyone &= !left.everyone;
        gone
    }
}

/// A message that mentions somebody.
pub struct Mentioning {
    pub id: String,
    pub channel_id: String,
    pub author_id: String,
    pub author_tag: String,
    pub content: String,
    pub targets: Targets,
}

impl Mentioning {
    /// `None` for a message that mentions nobody, or that no member wrote.
    pub fn of(message: &Message) -> Option<Self> {
        let author = &message.author;
        if author.bot || message.webhook_id.is_some() {
            return None;
        }
        let users = message.mentions.iter();
        let users = users.filter(|user| !user.bot && user.id != author.id);
        let targets = Targets {
            users: users
                .map(|user| (user.id.to_string(), user.name.clone()))
                .collect(),
            role_ids: message
                .mention_roles
                .iter()
                .map(ToString::to_string)
                .collect(),
            everyone: message.mention_everyone,
        };
        (!targets.is_empty()).then(|| Self {
            id: message.id.to_string(),
            channel_id: message.channel_id.to_string(),
            author_id: author.id.to_string(),
            author_tag: tag_of(author),
            content: cut_text(&message.content, LONGEST_CONTENT).to_string(),
            targets,
        })
    }

    pub fn age(&self) -> Option<TimeDelta> {
        Some(now() - created_at_of_id(&self.id)?)
    }
}

struct Memory {
    /// `None` once the message mentions nobody any more.
    messages: RecentMemory<Option<Arc<Mentioning>>>,
    /// Which time the bot had the module: see [`owner::times_taken`].
    taken: u32,
}

impl Memory {
    fn empty(taken: u32) -> Self {
        Self {
            messages: RecentMemory::keeping(MOST_KEPT),
            taken,
        }
    }
}

static MEMORY: LazyLock<Mutex<Memory>> = LazyLock::new(|| Mutex::new(Memory::empty(0)));

/// Without the messages the TypeScript bot may have seen change since.
fn memory() -> MutexGuard<'static, Memory> {
    let mut memory = MEMORY.lock().unwrap_or_else(PoisonError::into_inner);
    let taken = owner::times_taken(AUTOMOD);
    if memory.taken != taken {
        *memory = Memory::empty(taken);
    }
    memory
}

pub fn remember(message_id: u64, message: Arc<Mentioning>) {
    memory().messages.insert(message_id, Some(message));
}

pub fn of(message_id: u64) -> Option<Arc<Mentioning>> {
    memory().messages.get(message_id)?.clone()
}

/// The message as it was, `now` taking its place; `None` for one that isn't known, which
/// stays so.
pub fn replace(message_id: u64, now: Option<Arc<Mentioning>>) -> Option<Arc<Mentioning>> {
    let mut memory = memory();
    let known = memory.messages.get_mut(message_id)?;
    std::mem::replace(known, now)
}
