//! The last messages of the members: once one is changed or deleted, Discord doesn't say
//! what it held.
use std::{
    collections::BTreeMap,
    sync::{Mutex, MutexGuard, PoisonError},
    time::Instant,
};

use runique::prelude::*;
use twilight_model::channel::{
    Attachment, Message,
    message::sticker::{MessageSticker, StickerFormatType},
};

use crate::LOGS;
use base_discord_people::identities::IMAGES;
use base_settings::text;
use discord_shared::{calls::tag_of, owner};

/// Where Discord keeps the pictures that move.
const MOVING_IMAGES: &str = "https://media.discordapp.net";
/// Whatever the servers chose.
const LONGEST: Duration = Duration::from_secs(24 * 3600);
const USUAL_MOST: usize = 30_000;

static MOST: LazyLock<usize> = LazyLock::new(|| {
    let most = text("MESSAGE_SNAPSHOT_MAX_SIZE").and_then(|most| most.trim().parse().ok());
    most.unwrap_or(USUAL_MOST)
});

#[derive(Clone)]
pub struct File {
    pub name: String,
    pub url: String,
    /// Still served a moment after the message is gone.
    pub proxy_url: String,
    pub size: u64,
}

impl From<&Attachment> for File {
    fn from(file: &Attachment) -> Self {
        Self {
            name: file.filename.clone(),
            url: file.url.clone(),
            proxy_url: file.proxy_url.clone(),
            size: file.size,
        }
    }
}

#[derive(Clone)]
pub struct Sticker {
    pub name: String,
    pub url: String,
    /// The others are animations Discord can't show in an embed.
    pub is_picture: bool,
}

impl From<&MessageSticker> for Sticker {
    fn from(sticker: &MessageSticker) -> Self {
        let id = sticker.id;
        let (place, kind) = match sticker.format_type {
            StickerFormatType::Lottie => (IMAGES, "json"),
            StickerFormatType::Gif => (MOVING_IMAGES, "gif"),
            _ => (IMAGES, "png"),
        };
        Self {
            name: sticker.name.clone(),
            url: format!("{place}/stickers/{id}.{kind}"),
            is_picture: sticker.format_type != StickerFormatType::Lottie,
        }
    }
}

#[derive(Clone)]
pub struct Remembered {
    pub channel: u64,
    pub author: u64,
    pub author_tag: String,
    pub content: String,
    pub files: Vec<File>,
    pub stickers: Vec<Sticker>,
    pub is_pinned: bool,
    /// How many embeds it shows.
    pub embeds: usize,
    since: Instant,
}

impl Remembered {
    pub fn of(message: &Message) -> Self {
        Self {
            channel: message.channel_id.get(),
            author: message.author.id.get(),
            author_tag: tag_of(&message.author),
            content: message.content.clone(),
            files: message.attachments.iter().map(File::from).collect(),
            stickers: message.sticker_items.iter().map(Sticker::from).collect(),
            is_pinned: message.pinned,
            embeds: message.embeds.len(),
            since: Instant::now(),
        }
    }

    /// Whether the server, which chose `hours`, still wants it remembered.
    pub fn is_kept(&self, hours: i32) -> bool {
        let hours = u64::try_from(hours).unwrap_or(0);
        self.since.elapsed() <= Duration::from_secs(hours * 3600)
    }

    /// As the dashboard finds the member in it.
    pub fn author_named(&self) -> String {
        format!("{} (<@{}>)", self.author_tag, self.author)
    }
}

#[derive(Default)]
struct Memory {
    /// Each with its place in `order`.
    messages: HashMap<u64, (u64, Remembered)>,
    /// The messages, the oldest first.
    order: BTreeMap<u64, u64>,
    last_place: u64,
    /// Which time the bot had the module: see [`owner::times_taken`].
    taken: u32,
}

impl Memory {
    fn take(&mut self, id: u64) -> Option<Remembered> {
        let (place, message) = self.messages.remove(&id)?;
        self.order.remove(&place);
        Some(message)
    }

    fn drop_oldest(&mut self) {
        while let Some((_, id)) = self.order.first_key_value() {
            let id = *id;
            let is_old = |(_, message): &(u64, Remembered)| message.since.elapsed() > LONGEST;
            let is_extra = self.messages.len() > *MOST;
            if !is_extra && !self.messages.get(&id).is_some_and(is_old) {
                return;
            }
            self.take(id);
        }
    }
}

static MEMORY: LazyLock<Mutex<Memory>> = LazyLock::new(Mutex::default);

/// Without the messages the TypeScript bot may have seen change since.
fn memory() -> MutexGuard<'static, Memory> {
    let mut memory = MEMORY.lock().unwrap_or_else(PoisonError::into_inner);
    let taken = owner::times_taken(LOGS);
    if memory.taken != taken {
        *memory = Memory {
            taken,
            ..Memory::default()
        };
    }
    memory
}

pub fn remember(id: u64, message: Remembered) {
    let mut memory = memory();
    memory.take(id);
    memory.last_place += 1;
    let place = memory.last_place;
    memory.messages.insert(id, (place, message));
    memory.order.insert(place, id);
    memory.drop_oldest();
}

pub fn recall(id: u64) -> Option<Remembered> {
    let memory = memory();
    memory.messages.get(&id).map(|(_, message)| message.clone())
}

/// What it shows beside its words may change without them: a pin, a link just drawn.
pub fn follow(id: u64, message: &Message) {
    let mut memory = memory();
    if let Some((_, known)) = memory.messages.get_mut(&id) {
        known.files = message.attachments.iter().map(File::from).collect();
        known.is_pinned = message.pinned;
        known.embeds = message.embeds.len();
    }
}

/// [`recall`], and forgets it.
pub fn take(id: u64) -> Option<Remembered> {
    memory().take(id)
}

pub fn forget(id: u64) {
    memory().take(id);
}
