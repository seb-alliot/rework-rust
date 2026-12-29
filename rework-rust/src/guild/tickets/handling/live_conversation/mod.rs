//! What is being said in the channel of a ticket, in the shape of Discord's
//! API that the reader of the dashboard draws, with the names of the mentions
//! and how each author showed (the bot's `transcriptData.ts`).
mod mentions;
mod shown_message;

use runique::prelude::{
    Serialize,
    serde_json::{Map, Value, json},
    *,
};

use base_discord::{
    requests::api::as_bot,
    server_content::{
        channels::{self, Found},
        server::{self, Member, Server, kind},
    },
};
use base_writing::{format::iso_date, sent_values::date_in};
use entities_support::ticket_web_message as written_elsewhere;
use mentions::{Mentioned, commanders, members_of, texts_of};
use shown_message::{
    account_name, author_id, filled, list, made_up_id, member_of, shown_author, shown_message,
};

const PICTURE: u16 = 128;

/// The latest messages of the channel shown.
const MOST_MESSAGES: usize = 50;

type Members = HashMap<String, Arc<Option<Member>>>;

/// A conversation as the page reads it.
#[derive(Default, Serialize)]
pub(crate) struct Conversation {
    pub messages: Vec<Value>,
    pub entities: Value,
    pub authors: Map<String, Value>,
}

impl Conversation {
    /// From one already written, a transcript's.
    pub fn written(conversation: Value) -> Self {
        let Value::Object(mut parts) = conversation else {
            return Self::empty();
        };
        let messages = match parts.remove("messages") {
            Some(Value::Array(messages)) => messages,
            _ => Vec::new(),
        };
        let authors = match parts.remove("authors") {
            Some(Value::Object(authors)) => authors,
            _ => Map::new(),
        };
        let entities = parts.remove("entities").unwrap_or_else(|| json!({}));
        Self {
            messages,
            entities,
            authors,
        }
    }

    pub fn empty() -> Self {
        Self {
            entities: json!({}),
            ..Default::default()
        }
    }

    /// Adds what was written outside Discord (the web form, an e-mail, the
    /// dashboard), each message at its date.
    pub fn add_written_elsewhere(&mut self, messages: &[written_elsewhere::Model]) {
        if messages.is_empty() {
            return;
        }
        for message in messages {
            let name = message.author_name.as_str();
            let known = message.author_id.as_deref().filter(|id| !id.is_empty());
            let author_id = known.map_or_else(|| made_up_id('9', name), String::from);
            self.messages.push(json!({
                "id": message.id,
                "channel_id": "",
                "type": 0,
                "author": {
                    "id": author_id,
                    "username": name,
                    "global_name": name,
                    "discriminator": "0",
                    "avatar": null,
                },
                "content": message.content,
                "timestamp": iso_date(&message.created_at),
                "edited_timestamp": null,
                "tts": false,
                "mention_everyone": false,
                "mentions": [],
                "mention_roles": [],
                "attachments": [],
                "embeds": [],
                "pinned": false,
            }));
            self.authors.entry(author_id).or_insert_with(|| {
                json!({
                    "displayName": name,
                    "avatarUrl": "",
                    "bot": false,
                    "verified": false,
                })
            });
        }
        self.messages
            .sort_by_cached_key(|message| message["timestamp"].as_str().and_then(date_in));
    }
}

fn text<'a>(value: &'a Value, name: &str) -> &'a str {
    value.get(name).and_then(Value::as_str).unwrap_or_default()
}

/// The message another one answers, in the same channel; `None` when it was
/// deleted.
fn answered(message: &Value) -> Option<&Value> {
    let reference = filled(message, "message_reference")?;
    let is_same_channel = reference.get("channel_id") == message.get("channel_id");
    filled(message, "referenced_message").filter(|_| is_same_channel)
}

/// Whether a ticket can live in the channel: a text one, or a thread.
fn holds_a_ticket(channel: &Found) -> bool {
    channel.is_text()
        || matches!(
            channel.kind,
            kind::ANNOUNCEMENT_THREAD | kind::PUBLIC_THREAD | kind::PRIVATE_THREAD
        )
}

/// The name of the channel and its latest messages, the oldest first. Without
/// a channel Discord still shows, there is no name and nothing was said.
pub(crate) async fn read(channel_id: Option<&str>) -> (Option<String>, Conversation) {
    let Some(channel_id) = channel_id else {
        return (None, Conversation::empty());
    };
    let path = format!("/channels/{channel_id}/messages?limit={MOST_MESSAGES}");
    let (channel, messages) = tokio::join!(channels::read(channel_id), as_bot::<Vec<Value>>(&path));
    let channel = channel.ok().flatten().filter(holds_a_ticket);
    let Some((name, guild_id)) = channel.and_then(|found| Some((found.name, found.guild_id?)))
    else {
        return (None, Conversation::empty());
    };
    let mut messages = messages.unwrap_or_default();
    if messages.is_empty() {
        return (Some(name), Conversation::empty());
    }
    messages.reverse();

    // The server of the channel: the staff's own, for some tickets.
    let conversation = shown_in(&guild_id, &messages).await;
    (Some(name), conversation)
}

/// The conversation `messages` make, the oldest first, in the channel of the server
/// `guild_id`.
pub(crate) async fn shown_in(guild_id: &str, messages: &[Value]) -> Conversation {
    let (known, members) = tokio::join!(server::server(guild_id), members_of(guild_id, messages));
    let known = known.ok();
    let server = known.as_deref().and_then(Option::as_ref);
    as_shown(messages, server, &members)
}

fn as_shown(messages: &[Value], server: Option<&Server>, members: &Members) -> Conversation {
    let mut mentioned = Mentioned::default();
    let mut authors: Map<String, Value> = Map::new();
    let mut shown: Vec<Value> = Vec::with_capacity(messages.len());
    for message in messages {
        let answered = answered(message);
        shown.push(shown_message(message, answered, server, members));

        for message in [Some(message), answered].into_iter().flatten() {
            let user = &message["author"];
            let is_webhook = filled(message, "webhook_id").is_some();
            let member = member_of(members, text(user, "id")).filter(|_| !is_webhook);
            authors
                .entry(author_id(message))
                .or_insert_with(|| shown_author(user, member, server));
        }
        for user in commanders(message) {
            let member = member_of(members, text(user, "id"));
            authors
                .entry(text(user, "id"))
                .or_insert_with(|| shown_author(user, member, server));
        }

        let mut texts = texts_of(message);
        texts.extend(answered.map(|answered| text(answered, "content")));
        mentioned.add_text(&texts.join("\n"), server, members);
        // Discord names those it found itself, even gone from the server.
        for user in list(message, "mentions") {
            let id = text(user, "id");
            let name =
                member_of(members, id).map_or_else(|| account_name(user), Member::shown_name);
            mentioned
                .users
                .entry(id)
                .or_insert_with(|| json!({ "name": name }));
        }
        for role in list(message, "mention_roles").filter_map(Value::as_str) {
            mentioned.add_role(server, role);
        }
    }
    Conversation {
        messages: shown,
        entities: mentioned.shown(),
        authors,
    }
}
