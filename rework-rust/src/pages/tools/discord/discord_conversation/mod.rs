//! A Discord conversation as the bot keeps it (a ticket, a transcript): the
//! messages in the format of Discord's API, the names of their mentions and
//! the authors as they were. Drawn by `components/discord/conversation.html` the
//! way @arcscord/discord-ui draws it in the Svelte dashboard.
mod api_messages;
mod attachments;
mod authors;
mod components;
mod lone_message;
mod shown_message;

use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::discord_text::pieces_named;
use crate::writing::translated_texts::number;
use api_messages::{ApiAttachment, ApiMessage};
use attachments::{
    Embed, Media, ShownFile, attachment_key, embed_of, emoji_of, file_of, kind_of, sticker_of,
};
use authors::{ShownAuthor, author_of};
use components::{kind, part_of};
use shown_message::{Reply, long_date, moment};

pub use authors::user_name;
pub use lone_message::{LoneFile, LoneMessage};
pub use shown_message::ShownMessage;

/// `MessageType`: an answer to a message, a slash command.
const REPLY: u8 = 19;

const SLASH_COMMAND: u8 = 20;

/// `MessageFlags`.
const SUPPRESS_EMBEDS: u64 = 1 << 2;

const COMPONENTS_V2: u64 = 1 << 15;

/// What the bot sends: `{ messages, entities, authors }`.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Conversation {
    pub messages: Vec<ApiMessage>,
    entities: Entities,
    authors: HashMap<String, KeptAuthor>,
}

/// The names of what the messages mention, by id.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Entities {
    users: HashMap<String, Named>,
    roles: HashMap<String, Named>,
    channels: HashMap<String, Named>,
}

#[derive(Deserialize)]
struct Named {
    name: String,
}

/// What is known around the messages when they are drawn.
#[derive(Clone, Copy)]
struct Known<'a> {
    entities: &'a Entities,
    authors: &'a HashMap<String, KeptAuthor>,
}

/// An author as they were shown when the messages were kept.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct KeptAuthor {
    display_name: String,
    avatar_url: String,
    color: Option<String>,
    bot: bool,
    verified: bool,
}

impl Conversation {
    /// The messages in their order, their days and times where the server is.
    pub fn shown(&self, zone: &Tz) -> Vec<ShownMessage> {
        let known = self.known();
        let mut all: Vec<ShownMessage> = Vec::with_capacity(self.messages.len());
        for message in &self.messages {
            let mut shown = known.show(message, zone);
            let last_day = all.last().map_or("", |last| last.day.as_str());
            shown.is_new_day = !shown.day.is_empty() && shown.day != last_day;
            all.push(shown);
        }
        all
    }

    /// The author of a message, as they were then when the bot kept it.
    pub fn author_of(&self, message: &ApiMessage) -> ShownAuthor {
        self.known().author_of(message)
    }

    fn known(&self) -> Known<'_> {
        Known {
            entities: &self.entities,
            authors: &self.authors,
        }
    }
}

impl Entities {
    /// `named`: `@Name` or `#channel`, by id. The members and the roles are written the
    /// same.
    pub fn of(named: HashMap<String, String>) -> Self {
        let mut entities = Self::default();
        for (id, name) in named {
            let kind = if name.starts_with('#') {
                &mut entities.channels
            } else {
                &mut entities.users
            };
            let name = name.trim_start_matches(['#', '@']).to_string();
            kind.insert(id, Named { name });
        }
        entities
    }
}

impl Known<'_> {
    /// The name of the mention of `id`, as Discord writes it.
    fn name_of(&self, id: &str) -> Option<String> {
        let Entities {
            users,
            roles,
            channels,
        } = self.entities;
        let someone = || roles.get(id).or_else(|| users.get(id));
        channels
            .get(id)
            .map(|channel| format!("#{}", channel.name))
            .or_else(|| Some(format!("@{}", someone()?.name)))
    }

    fn show(&self, message: &ApiMessage, zone: &Tz) -> ShownMessage {
        let text = |text: &str| pieces_named(text, &|id| self.name_of(id));
        let local = message.timestamp.map(|time| time.with_timezone(zone));
        let attachments = &message.attachments;
        let is_v2 = message.flags & COMPONENTS_V2 != 0;
        let embeds: Vec<Embed> = if is_v2 || message.flags & SUPPRESS_EMBEDS != 0 {
            Vec::new()
        } else {
            message
                .embeds
                .iter()
                .map(|embed| embed_of(embed, &text, zone))
                .collect()
        };
        let (media, files) = if is_v2 {
            Default::default()
        } else {
            attached(attachments, &embeds)
        };
        ShownMessage {
            id: message.id.clone(),
            day: local
                .map(|time| time.format("%Y-%m-%d").to_string())
                .unwrap_or_default(),
            day_label: local
                .map(|time| long_date(time.date_naive()))
                .unwrap_or_default(),
            is_new_day: false,
            author: self.author_of(message),
            time: local.map(|time| moment(&time)).unwrap_or_default(),
            iso: message
                .timestamp
                .map(|time| time.to_rfc3339())
                .unwrap_or_default(),
            is_edited: message.edited_timestamp.is_some(),
            reply: self.reply_of(message),
            text: if is_v2 {
                Vec::new()
            } else {
                text(&message.content)
            },
            parts: if is_v2 {
                message
                    .components
                    .iter()
                    .filter_map(|component| part_of(component, attachments, &text, true))
                    .collect()
            } else {
                Vec::new()
            },
            media,
            files,
            stickers: message
                .sticker_items
                .iter()
                .filter_map(sticker_of)
                .collect(),
            embeds,
            rows: if is_v2 {
                Vec::new()
            } else {
                message
                    .components
                    .iter()
                    .filter(|component| kind(component) == 1)
                    .filter_map(|component| part_of(component, attachments, &text, false))
                    .collect()
            },
            reactions: message
                .reactions
                .iter()
                .filter(|reaction| reaction.count > 0)
                .filter_map(|reaction| {
                    let mut shown = emoji_of(&reaction.emoji)?;
                    shown.count = number(reaction.count);
                    Some(shown)
                })
                .collect(),
            searched: searched_text(message).to_lowercase(),
        }
    }

    fn reply_of(&self, message: &ApiMessage) -> Option<Reply> {
        match message.kind {
            REPLY => match &message.referenced_message {
                Some(Some(quoted)) => Some(Reply {
                    kind: "message",
                    author: Some(self.author_of(quoted)),
                    content: quoted.content.clone(),
                    command: String::new(),
                }),
                Some(None) if message.message_reference.is_some() => Some(Reply {
                    kind: "gone",
                    author: None,
                    content: String::new(),
                    command: String::new(),
                }),
                _ => None,
            },
            SLASH_COMMAND => message
                .interaction
                .as_ref()
                .filter(|used| !used.name.is_empty())
                .map(|used| Reply {
                    kind: "command",
                    author: Some(self.kept(author_of(&used.user))),
                    content: String::new(),
                    command: format!("/{}", used.name),
                }),
            _ => None,
        }
    }
}

/// The images and videos of a message, then its other files.
fn attached(attachments: &[ApiAttachment], embeds: &[Embed]) -> (Vec<Media>, Vec<ShownFile>) {
    // An image of an embed isn't shown twice.
    let in_embeds: Vec<&str> = embeds
        .iter()
        .flat_map(|embed| [&embed.image, &embed.thumbnail, &embed.footer_icon])
        .filter_map(|url| url.as_deref().map(attachment_key))
        .collect();
    let (mut media, mut files) = (Vec::new(), Vec::new());
    for attachment in attachments {
        if in_embeds.contains(&attachment_key(&attachment.url)) {
            continue;
        }
        let name = &attachment.filename;
        match kind_of(attachment.content_type.as_deref(), name) {
            kind @ ("image" | "video") => media.push(Media {
                url: attachment.url.clone(),
                alt: attachment.description.as_ref().unwrap_or(name).clone(),
                is_video: kind == "video",
                is_spoiler: name.starts_with("SPOILER_"),
            }),
            kind => files.push(file_of(attachment, kind == "audio")),
        }
    }
    (media, files)
}

/// What the search reads of a message: its text, the titles and descriptions
/// of its embeds.
pub fn searched_text(message: &ApiMessage) -> String {
    let mut searched = message.content.clone();
    let embeds = message.embeds.iter();
    for part in embeds.flat_map(|embed| [&embed.title, &embed.description]) {
        let Some(part) = part.as_deref().filter(|part| !part.is_empty()) else {
            continue;
        };
        if !searched.is_empty() {
            searched.push('\n');
        }
        searched.push_str(part);
    }
    searched
}
