//! `/support/{guild_id}` and `/support/track/{token}`: a server's support
//! desk for people who aren't on Discord. The first opens a ticket, the
//! second follows it with the link given then.
mod texts;
pub mod writes;

use runique::chrono_tz::Tz;
use runique::{axum::extract::Request, prelude::*, translation::t};

use super::{is_plain, rendered};
use base_web::{request::VisitorIp, response::Failure};
use frontend::link_preview;
use guild_tickets::outside_discord::shown::{self, FollowedMessage, OfferedType};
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

#[derive(Serialize)]
struct Kind {
    id: String,
    name: String,
}

/// A message just sent, as its route gives it back.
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

impl From<FollowedMessage> for Message {
    fn from(followed: FollowedMessage) -> Self {
        let at = followed.created_at.0.and_utc();
        Self {
            is_staff: followed.is_staff,
            author: followed.author_name,
            content: followed.content,
            at: LocalDate::of(&at, Written::Precise, &ZONE),
        }
    }
}

impl From<OfferedType> for Kind {
    fn from(offered: OfferedType) -> Self {
        Self {
            id: offered.id,
            name: offered.name,
        }
    }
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
    Extension(engine): Extension<AEngine>,
    request: Request,
) -> Response {
    if !is_plain(&guild_id) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let request = match link_preview(request).await {
        Ok(preview) => return preview,
        Err(request) => *request,
    };
    let mut page = SupportPage::named("pub_ticket_new");
    match shown::desk(&engine, &guild_id).await {
        Ok(saved) => {
            page.subtitle = saved.title;
            page.desk = Some(Desk {
                is_open: saved.enabled,
                submits: format!("/support/{}/submit", saved.guild_id),
                intro: saved.description,
                kinds: saved.ticket_types.into_iter().map(Kind::from).collect(),
            });
            page.server = Some(Server {
                id: saved.guild_id,
                name: saved.guild_name,
                icon: saved.icon_url.unwrap_or_default(),
            });
        }
        Err(failure) => page.failure = why_not(failure),
    }
    rendered(request, TEMPLATE, "support", &page).await
}

/// `/support/track/{token}`.
pub async fn tracked_ticket(
    Path(TokenInPath { token }): Path<TokenInPath>,
    Extension(engine): Extension<AEngine>,
    visitor: VisitorIp,
    request: Request,
) -> Response {
    if !is_plain(&token) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let request = match link_preview(request).await {
        Ok(preview) => return preview,
        Err(request) => *request,
    };
    let mut page = SupportPage::named("pub_ticket_track_title");
    let read = if shown::may_read(&visitor) {
        shown::followed(&engine, &token).await
    } else {
        let why = t("api.too_many_requests_later");
        Err(Failure::refused(StatusCode::TOO_MANY_REQUESTS, &why))
    };
    match read {
        Ok(saved) => {
            page.subtitle = page.title.clone();
            page.server = Some(Server {
                id: saved.guild_id,
                name: saved.guild_name,
                icon: String::new(),
            });
            page.ticket = Some(Ticket {
                replies: format!("/support/track/{token}/reply"),
                reason: saved.reason,
                status: ticket_state(saved.status.to_string()),
                messages: saved.messages.into_iter().map(Message::from).collect(),
            });
        }
        Err(failure) => page.failure = why_not(failure),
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

fn why_not(failure: Failure) -> String {
    failure
        .said()
        .unwrap_or_else(|| text("pub_ticket_load_failed"))
}
