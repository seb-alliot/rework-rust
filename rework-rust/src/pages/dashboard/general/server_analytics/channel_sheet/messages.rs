//! What is in the channel, and what was taken out of it: the tabs « Contenu » and
//! « Modération ».
use runique::prelude::serde_json::Value;
use runique::prelude::*;

use super::{Opened, answer::Message};
use crate::drawing::{chart_card::written_number, sheet_parts::Person};
use pages_core::dashboard::shared::{
    discord::{
        discord_conversation::ShownMessage,
        logged_messages::{Logged, entities, mentioned},
    },
    forms::form_choices::{self, Identity},
    writing::{
        local_dates::{DatedText, LocalDate},
        translated_texts::{text, text_with},
    },
};

/// The longest a message is shown, and a pinned one.
const LONGEST: usize = 240;
const LONGEST_PINNED: usize = 140;

#[derive(Serialize)]
pub struct Posted {
    attachments: String,
    replies: String,
    from_bots: String,
    pinned: Vec<Pinned>,
    threads: Vec<Thread>,
    messages: Vec<Shown>,
    /// Said when there is no message.
    empty: String,
    links: Vec<Link>,
}

#[derive(Serialize)]
struct Pinned {
    author: String,
    date: LocalDate,
    content: String,
}

#[derive(Serialize)]
struct Thread {
    name: String,
    detail: String,
    /// Its state, and the tone of it.
    state: Option<(String, &'static str)>,
}

#[derive(Serialize)]
struct Shown {
    author: Person,
    has_media: bool,
    deleted: Option<DatedText>,
    /// The message alone, as `discord_conversation` takes them.
    drawn: Vec<ShownMessage>,
    is_empty: bool,
}

/// A channel it is linked with, often of another server.
#[derive(Serialize)]
struct Link {
    server: String,
    channel: String,
    direction: String,
    state: String,
    tone: &'static str,
}

#[derive(Serialize)]
pub struct Deleted {
    /// The messages are recorded.
    is_recorded: bool,
    deleted: String,
    edited: String,
    most: Vec<(Person, String)>,
    messages: Vec<Shown>,
    alerts: Vec<Alert>,
}

#[derive(Serialize)]
struct Alert {
    kind: String,
    status: String,
    reason: String,
    date: LocalDate,
    confidence: String,
}

impl Posted {
    pub async fn of(opened: &Opened<'_>) -> Self {
        let content = &opened.answer.content;
        let count = |count: Option<i64>| count.unwrap_or_default().to_string();
        let messages = if content.logging.available {
            messages(opened, &content.recent_messages, false).await
        } else {
            Vec::new()
        };
        Self {
            attachments: written_number(content.counters.attachments),
            replies: written_number(content.counters.replies),
            from_bots: written_number(content.counters.bot_messages),
            pinned: content
                .pinned
                .iter()
                .map(|pinned| Pinned {
                    author: pinned.author_name.clone(),
                    date: opened.moment(pinned.created_at.as_ref()),
                    content: if pinned.content.is_empty() {
                        text("chd_empty_message")
                    } else {
                        cut_message(&pinned.content, LONGEST_PINNED)
                    },
                })
                .collect(),
            threads: content
                .threads
                .iter()
                .map(|thread| Thread {
                    name: thread.name.clone(),
                    detail: text_with(
                        "chd_thread_stats",
                        &[
                            ("messages", &count(thread.message_count)),
                            ("members", &count(thread.member_count)),
                        ],
                    ),
                    state: if thread.locked {
                        Some((text("chd_thread_locked"), "danger"))
                    } else {
                        thread
                            .archived
                            .then(|| (text("chd_thread_archived"), "neutral"))
                    },
                })
                .collect(),
            messages,
            empty: opened.nothing(content.logging.available),
            links: content
                .links
                .iter()
                .map(|link| Link {
                    server: link
                        .other_guild_name
                        .clone()
                        .unwrap_or_else(|| link.other_guild_id.clone()),
                    channel: format!(
                        "#{}",
                        link.other_channel_name
                            .as_deref()
                            .unwrap_or(&link.other_channel_id)
                    ),
                    direction: link.direction.clone(),
                    state: text(if link.enabled {
                        "chd_link_enabled"
                    } else {
                        "chd_link_disabled"
                    }),
                    tone: if link.enabled { "success" } else { "neutral" },
                })
                .collect(),
        }
    }
}

impl Deleted {
    pub async fn of(opened: &Opened<'_>) -> Self {
        let moderation = &opened.answer.moderation;
        let nobody = HashMap::new();
        Self {
            is_recorded: moderation.available,
            deleted: written_number(moderation.deleted),
            edited: written_number(moderation.edited),
            most: moderation
                .top_deleted
                .iter()
                .map(|author| {
                    let name = author.user_tag.as_deref();
                    let (guild_id, id) = (opened.guild_id(), &author.user_id);
                    (
                        Person::of(guild_id, opened.files, &nobody, id, name, None),
                        written_number(author.count),
                    )
                })
                .collect(),
            messages: messages(opened, &moderation.recent_deleted, true).await,
            alerts: opened
                .answer
                .health
                .alerts
                .iter()
                .map(|alert| Alert {
                    kind: alert.kind.clone(),
                    status: alert.status.clone(),
                    reason: alert.reason.clone().unwrap_or_else(|| "–".to_string()),
                    date: opened.moment(alert.created_at.as_ref()),
                    confidence: text_with(
                        "chd_confidence",
                        &[("value", &written_number(alert.confidence))],
                    ),
                })
                .collect(),
        }
    }
}

/// `are_deleted`: they are dated by when they were.
async fn messages(opened: &Opened<'_>, messages: &[Message], are_deleted: bool) -> Vec<Shown> {
    if messages.is_empty() {
        return Vec::new();
    }
    let written: Vec<String> = messages
        .iter()
        .map(|message| cut_message(message.content.as_deref().unwrap_or_default(), LONGEST))
        .collect();
    let texts: Vec<&str> = written.iter().map(String::as_str).collect();
    let authors: Vec<&str> = messages
        .iter()
        .map(|message| message.author_id.as_str())
        .collect();
    let (names, known) = tokio::join!(
        mentioned(opened.visit, &texts),
        form_choices::members(opened.visit, &authors),
    );
    let entities = entities(names);
    messages
        .iter()
        .zip(&texts)
        .map(|(message, content)| message.shown(opened, content, &entities, &known, are_deleted))
        .collect()
}

impl Message {
    fn shown(
        &self,
        opened: &Opened<'_>,
        content: &str,
        entities: &Value,
        known: &HashMap<String, Identity>,
        is_deleted: bool,
    ) -> Shown {
        let name = self.author_name.as_deref();
        let avatar_url = self.author_avatar.as_deref();
        let (guild_id, id) = (opened.guild_id(), &self.author_id);
        Shown {
            author: Person::of(guild_id, opened.files, known, id, name, avatar_url),
            has_media: !is_deleted && (self.has_attachment || self.embed_count > 0),
            deleted: is_deleted
                .then(|| DatedText::of("chd_deleted_at", opened.moment(self.deleted_at.as_ref()))),
            drawn: Logged {
                id: &self.message_id,
                author_id: id,
                author_name: name.unwrap_or(id),
                author_avatar: avatar_url,
                is_bot: self.is_bot,
                content,
                date: if is_deleted {
                    self.deleted_at
                } else {
                    self.created_at
                },
                edited_at: self.edited_at.as_deref().filter(|_| !is_deleted),
            }
            .drawn(entities, opened.zone),
            is_empty: content.is_empty(),
        }
    }
}

fn cut_message(content: &str, most: usize) -> String {
    let mut shown: String = content.chars().take(most).collect();
    if shown.len() < content.len() {
        shown.push('…');
    }
    shown
}
