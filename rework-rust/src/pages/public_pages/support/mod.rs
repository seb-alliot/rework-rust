//! `/support/{guild_id}` and `/support/track/{token}`: a server's support
//! desk for people who aren't on Discord. The first opens a ticket, the
//! second follows it with the link given then.
mod texts;
pub mod writes;

use chrono_tz::Tz;
use runique::{
    axum::{extract::Request, http::request::Parts},
    prelude::*,
    translation::current_lang,
};

use super::{is_plain, rendered};
use base_bot::relay::{Refusal, read_from_bot_or_why};
use frontend::link_preview;
use tools::writing::{
    kept_texts::kept_texts,
    local_dates::{LocalDate, Written},
    ticket_states::ticket_state,
    translated_texts::{Texts, text},
};

const TEMPLATE: &str = "pages/support.html";
/// Where the server writes the dates, until the browser does.
const ZONE: Tz = Tz::Europe__Paris;

#[derive(Deserialize)]
pub struct GuildInPath {
    /// Its id, or the name it chose for this address.
    guild_id: String,
}

#[derive(Deserialize)]
pub struct TokenInPath {
    token: String,
}

/// `GET /api/public/tickets/{guild_id}/info`
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SavedDesk {
    guild_id: String,
    guild_name: String,
    icon_url: Option<String>,
    enabled: bool,
    title: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    ticket_types: Vec<Kind>,
}

#[derive(Deserialize, Serialize)]
struct Kind {
    id: String,
    name: String,
}

/// `GET /api/public/tickets/track/{token}`
#[derive(Deserialize)]
struct Tracked {
    ticket: SavedTicket,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SavedTicket {
    guild_id: String,
    guild_name: String,
    #[serde(default)]
    reason: Option<String>,
    status: String,
    #[serde(default)]
    messages: Vec<SavedMessage>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SavedMessage {
    author_name: String,
    is_staff: bool,
    content: String,
    created_at: DateTime<Utc>,
}

/// What `pages/support.html` shows: a desk or a ticket, or why there is none.
#[derive(Serialize)]
struct SupportPage {
    title: String,
    failure: String,
    server: Option<Server>,
    subtitle: String,
    desk: Option<Desk>,
    ticket: Option<Ticket>,
    text: &'static Texts,
}

#[derive(Serialize)]
struct Server {
    id: String,
    name: String,
    icon: String,
}

#[derive(Serialize)]
struct Desk {
    is_open: bool,
    /// Where a request is sent.
    submits: String,
    /// The description of the Discord panel, in Markdown.
    intro: String,
    kinds: Vec<Kind>,
}

#[derive(Serialize)]
struct Ticket {
    /// Where a reply is sent.
    replies: String,
    reason: String,
    status: String,
    messages: Vec<Message>,
}

#[derive(Serialize)]
struct Message {
    is_staff: bool,
    author: String,
    content: String,
    at: LocalDate,
}

impl From<SavedMessage> for Message {
    fn from(saved: SavedMessage) -> Self {
        Self {
            is_staff: saved.is_staff,
            author: saved.author_name,
            content: saved.content,
            at: LocalDate::of(&saved.created_at, Written::Precise, &ZONE),
        }
    }
}

/// `/support/{guild_id}`.
pub async fn new_ticket(
    Path(GuildInPath { guild_id }): Path<GuildInPath>,
    parts: Parts,
    request: Request,
) -> Response {
    if !is_plain(&guild_id) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let request = match link_preview(request).await {
        Ok(preview) => return preview,
        Err(request) => request,
    };
    let path = format!("/api/public/tickets/{guild_id}/info");
    let mut page = SupportPage::named("pub_ticket_new");
    match read_from_bot_or_why::<SavedDesk>(&parts, &path).await {
        Ok(saved) => {
            page.subtitle = saved.title;
            page.desk = Some(Desk {
                is_open: saved.enabled,
                submits: format!("/support/{}/submit", saved.guild_id),
                intro: saved.description,
                kinds: saved.ticket_types,
            });
            page.server = Some(Server {
                id: saved.guild_id,
                name: saved.guild_name,
                icon: saved.icon_url.unwrap_or_default(),
            });
        }
        Err(refusal) => page.failure = why_not(refusal),
    }
    rendered(request, TEMPLATE, "support", &page).await
}

/// `/support/track/{token}`.
pub async fn tracked_ticket(
    Path(TokenInPath { token }): Path<TokenInPath>,
    parts: Parts,
    request: Request,
) -> Response {
    if !is_plain(&token) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let request = match link_preview(request).await {
        Ok(preview) => return preview,
        Err(request) => request,
    };
    let path = format!("/api/public/tickets/track/{token}");
    let mut page = SupportPage::named("pub_ticket_track_title");
    match read_from_bot_or_why::<Tracked>(&parts, &path).await {
        Ok(Tracked { ticket: saved }) => {
            page.subtitle = page.title.clone();
            page.server = Some(Server {
                id: saved.guild_id,
                name: saved.guild_name,
                icon: String::new(),
            });
            page.ticket = Some(Ticket {
                replies: format!("/support/track/{token}/reply"),
                reason: saved.reason.unwrap_or_default(),
                status: ticket_state(saved.status),
                messages: saved.messages.into_iter().map(Message::from).collect(),
            });
        }
        Err(refusal) => page.failure = why_not(refusal),
    }
    rendered(request, TEMPLATE, "support", &page).await
}

impl SupportPage {
    fn named(title: &str) -> Self {
        Self {
            title: text(title),
            failure: String::new(),
            server: None,
            subtitle: String::new(),
            desk: None,
            ticket: None,
            text: kept_texts(texts::TEXTS),
        }
    }
}

/// The bot's own words are French: shown to who reads French only.
fn why_not(refusal: Refusal) -> String {
    refusal
        .message
        .filter(|_| current_lang().code() == "fr")
        .unwrap_or_else(|| text("pub_ticket_load_failed"))
}
