//! `/admin/messages`: which server a message comes from, as
//! `admin/MessageSearch.svelte`. `?q=`: what is searched, which the bot writes
//! to the journal; `?offset=`: the messages already shown.
use runique::prelude::*;

use administration_frame::{
    console::Console,
    figures::{ZONE, discord_image},
    visit::Visit,
};
use tools::{
    page::page_links::query_of,
    writing::{
        kept_texts::kept_texts,
        local_dates::{LocalDate, Written},
        translated_texts::{Texts, text, text_with},
    },
};

const TEMPLATE: &str = "pages/administration/message_search.html";
const PATH: &str = "/admin/messages";
const API: &str = "/api/admin/messages/search";

const TEXTS: &[&str] = &[
    "cns_bot",
    "cns_find",
    "cns_find_none_yet",
    "cns_msg_deleted",
    "cns_msg_edited",
    "cns_msg_id",
    "cns_msg_link",
    "cns_msg_more",
    "cns_msg_none",
    "cns_msg_none_about",
    "cns_msg_none_yet_about",
    "cns_msg_open",
    "cns_msg_ph",
    "cns_msg_server",
    "cns_search_clear",
];

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Asked {
    q: String,
    offset: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Found {
    /// The server of the link that was searched.
    link_guild: Option<FoundServer>,
    messages: Vec<FoundMessage>,
    has_more: bool,
}

#[derive(Deserialize)]
struct FoundServer {
    id: String,
    name: Option<String>,
    icon: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FoundMessage {
    guild_id: String,
    guild: FoundServer,
    channel_id: String,
    channel_name: String,
    message_id: String,
    author_id: String,
    author_name: String,
    is_bot: bool,
    content: String,
    attachments: Option<Vec<Attachment>>,
    created_at: DateTime<Utc>,
    edited_at: Option<DateTime<Utc>>,
    deleted_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
struct Attachment {
    name: String,
}

/// What `pages/administration/message_search.html` shows.
#[derive(Serialize)]
struct MessageSearch {
    asked: String,
    /// Why the search gave nothing.
    failure: Option<String>,
    /// The server the link leads to.
    link: Option<Server>,
    /// `None` before any search.
    messages: Option<Vec<Message>>,
    /// The address of the next ones.
    more: Option<String>,
    text: &'static Texts,
}

#[derive(Serialize)]
struct Server {
    id: String,
    name: String,
    icon: Option<String>,
}

#[derive(Serialize)]
struct Message {
    id: String,
    server: Server,
    channel: String,
    author: String,
    author_id: String,
    is_bot: bool,
    is_deleted: bool,
    is_edited: bool,
    content: String,
    attachments: Vec<String>,
    date: LocalDate,
    /// Where it is in Discord.
    href: String,
}

pub async fn message_search(Query(asked): Query<Asked>, visit: Visit) -> Response {
    let Asked { q, offset } = asked;
    let asked = q.trim().to_string();
    let from = |path: &str, offset: usize| {
        let offset = offset.to_string();
        let query = query_of(&[("q", &asked), ("offset", &offset)]);
        format!("{path}{query}")
    };
    let found = if asked.is_empty() {
        None
    } else {
        Some(visit.ask_bot_or_say::<Found>(&from(API, offset)).await)
    };
    let (found, failure) = match found {
        Some(Ok(found)) => (Some(found), None),
        Some(Err(why)) => (None, Some(why)),
        None => (None, None),
    };
    let more = found
        .as_ref()
        .filter(|found| found.has_more)
        .map(|found| from(PATH, offset + found.messages.len()));
    let (link, messages) = match found {
        Some(found) => (
            found.link_guild.map(Server::of),
            Some(found.messages.into_iter().map(Message::of).collect()),
        ),
        None => (None, None),
    };
    let console = Console::of(&visit.session, PATH).described(text("cns_msg_desc"));
    let page = MessageSearch {
        failure,
        link,
        messages,
        more,
        asked,
        text: kept_texts(TEXTS),
    };
    visit.show(TEMPLATE, &console, "search", &page).await
}

impl Server {
    fn of(server: FoundServer) -> Self {
        Self {
            name: server
                .name
                .unwrap_or_else(|| text_with("cns_server_named", &[("id", &server.id)])),
            icon: discord_image(server.icon.as_deref()),
            id: server.id,
        }
    }
}

impl Message {
    fn of(message: FoundMessage) -> Self {
        let attachments = message.attachments.unwrap_or_default();
        Self {
            href: format!(
                "https://discord.com/channels/{}/{}/{}",
                message.guild_id, message.channel_id, message.message_id
            ),
            id: message.message_id,
            server: Server::of(message.guild),
            channel: message.channel_name,
            author: message.author_name,
            author_id: message.author_id,
            is_bot: message.is_bot,
            is_deleted: message.deleted_at.is_some(),
            is_edited: message.edited_at.is_some(),
            content: message.content,
            attachments: attachments
                .iter()
                .map(|file| text_with("cns_msg_attachment", &[("name", &file.name)]))
                .collect(),
            date: LocalDate::of(&message.created_at, Written::DayAndTime, &ZONE),
        }
    }
}
