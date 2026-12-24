//! A Discord conversation as the bot keeps it (a ticket, a transcript): the
//! messages in the format of Discord's API, the names of their mentions and
//! the authors as they were. Drawn by `components/discord/conversation.html` the
//! way @arcscord/discord-ui draws it in the Svelte dashboard.
mod api_messages;
mod attachments;
mod authors;
mod components;
mod shown_message;

use chrono_tz::Tz;
use runique::prelude::*;

use super::discord_text::pieces_naming;
use crate::dashboard::shared::writing::translated_texts::number;
use api_messages::ApiMessage;
use attachments::{Embed, Media, attachment_key, embed_of, emoji_of, file_of, kind_of, sticker_of};
use authors::author_of;
use components::{kind, part_of};
use shown_message::{Reply, long_date, moment};

pub use authors::user_name;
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

#[derive(Deserialize, Default)]
#[serde(default)]
struct Entities {
    users: HashMap<String, Named>,
    roles: HashMap<String, Named>,
    channels: HashMap<String, Named>,
}

#[derive(Deserialize)]
struct Named {
    name: String,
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
        let names = self.names();
        let mut last_day = String::new();
        self.messages
            .iter()
            .map(|message| {
                let mut shown = self.show(message, &names, zone);
                shown.is_new_day = !shown.day.is_empty() && shown.day != last_day;
                last_day.clone_from(&shown.day);
                shown
            })
            .collect()
    }

    /// The name of each mention, as Discord writes it.
    fn names(&self) -> HashMap<String, String> {
        let users = self.entities.users.iter().chain(&self.entities.roles);
        users
            .map(|(id, named)| (id.clone(), format!("@{}", named.name)))
            .chain(
                self.entities
                    .channels
                    .iter()
                    .map(|(id, named)| (id.clone(), format!("#{}", named.name))),
            )
            .collect()
    }

    fn show(
        &self,
        message: &ApiMessage,
        names: &HashMap<String, String>,
        zone: &Tz,
    ) -> ShownMessage {
        let text = |text: &str| pieces_naming(text, names);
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
        // An image of an embed isn't shown twice.
        let in_embeds: Vec<&str> = embeds
            .iter()
            .flat_map(|embed| [&embed.image, &embed.thumbnail, &embed.footer_icon])
            .filter_map(|url| url.as_deref().map(attachment_key))
            .collect();
        let mut media = Vec::new();
        let mut files = Vec::new();
        for attachment in attachments.iter().filter(|_| !is_v2) {
            let key = attachment_key(&attachment.url);
            if in_embeds.contains(&key) {
                continue;
            }
            match kind_of(attachment.content_type.as_deref(), &attachment.filename) {
                kind @ ("image" | "video") => media.push(Media {
                    url: attachment.url.clone(),
                    alt: attachment
                        .description
                        .clone()
                        .unwrap_or_else(|| attachment.filename.clone()),
                    is_video: kind == "video",
                    is_spoiler: attachment.filename.starts_with("SPOILER_"),
                }),
                kind => files.push(file_of(attachment, kind == "audio")),
            }
        }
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

/// What the search reads of a message: its text, the titles and descriptions
/// of its embeds.
pub fn searched_text(message: &ApiMessage) -> String {
    std::iter::once(message.content.as_str())
        .chain(message.embeds.iter().flat_map(|embed| {
            [embed.title.as_deref(), embed.description.as_deref()]
                .into_iter()
                .flatten()
        }))
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}
