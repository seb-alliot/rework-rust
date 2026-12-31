//! The messages just deleted or edited, for `/snipe`, the sheet of a member and the
//! reports: in memory only, and for half an hour. A server asks for it to be done, and who
//! opted out is never in it: `discord_sanctions` sees to both.
// Bot: messageSnipeCache.ts.
use std::{
    cmp::Reverse,
    collections::VecDeque,
    sync::{Mutex, MutexGuard, PoisonError},
};

use runique::{
    chrono::{NaiveDateTime, TimeDelta},
    prelude::{HashMap, LazyLock},
};

use base_database::db::now;

use crate::owner;

/// The module that listens to them, as in the registry of the modules.
const SANCTIONS: &str = "sanctions";

const KEPT_FOR: TimeDelta = TimeDelta::minutes(30);
const SWEPT_EVERY: TimeDelta = TimeDelta::minutes(1);
const MOST_BY_CHANNEL: usize = 25;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Deleted,
    Edited,
}

#[derive(Clone, Debug)]
pub struct KeptMessage {
    pub kind: Kind,
    pub guild_id: u64,
    pub channel_id: u64,
    pub message_id: u64,
    pub author_id: u64,
    pub author_tag: String,
    /// What was deleted, or what it says once edited.
    pub content: String,
    /// What it said before it was edited.
    pub previous_content: Option<String>,
    pub attachment_count: usize,
    /// When it was deleted or edited.
    pub at: NaiveDateTime,
}

#[derive(Default)]
struct Memory {
    /// Those of a channel, the latest first.
    channels: HashMap<u64, VecDeque<KeptMessage>>,
    swept_at: NaiveDateTime,
    /// Which time the bot had the module: see [`owner::times_taken`].
    taken: u32,
}

impl Memory {
    fn retain(&mut self, is_kept: impl Fn(&KeptMessage) -> bool) {
        self.channels.retain(|_, messages| {
            messages.retain(&is_kept);
            !messages.is_empty()
        });
    }
}

static MEMORY: LazyLock<Mutex<Memory>> = LazyLock::new(Mutex::default);

/// Without what was kept before the TypeScript bot had the module: it may have been asked
/// to forget some of it since.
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

fn is_fresh(message: &KeptMessage, now: NaiveDateTime) -> bool {
    now - message.at < KEPT_FOR
}

pub fn keep(message: KeptMessage) {
    let now = now();
    let mut memory = memory();
    let channel = memory.channels.entry(message.channel_id).or_default();
    channel.push_front(message);
    channel.truncate(MOST_BY_CHANNEL);
    if now - memory.swept_at > SWEPT_EVERY {
        memory.swept_at = now;
        memory.retain(|message| is_fresh(message, now));
    }
}

/// The latest first.
pub fn of_channel(channel_id: u64, kind: Kind) -> Vec<KeptMessage> {
    let now = now();
    let memory = memory();
    let messages = memory.channels.get(&channel_id).into_iter().flatten();
    let found = messages.filter(|message| message.kind == kind && is_fresh(message, now));
    found.cloned().collect()
}

/// The last ones deleted of a member, whatever the channel; the latest first.
pub fn deleted_by(guild_id: u64, author_id: u64, limit: usize) -> Vec<KeptMessage> {
    let now = now();
    let memory = memory();
    let is_theirs = |message: &&KeptMessage| {
        message.kind == Kind::Deleted
            && message.guild_id == guild_id
            && message.author_id == author_id
            && is_fresh(message, now)
    };
    let messages = memory.channels.values().flatten().filter(is_theirs);
    let mut found: Vec<KeptMessage> = messages.cloned().collect();
    found.sort_by_key(|message| Reverse(message.at));
    found.truncate(limit);
    found
}

/// Those of a member who opted out, or of the whole server once it no longer wants any.
pub fn forget(guild_id: u64, author_id: Option<u64>) {
    memory().retain(|message| {
        let is_another = author_id.is_some_and(|author| author != message.author_id);
        message.guild_id != guild_id || is_another
    });
}
