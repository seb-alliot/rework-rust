//! `/support/{guild_id}` and `/support/track/{token}`: a server's support
//! desk for people who aren't on Discord. The first opens a ticket, the
//! second follows it with the link given then. Their script reads the desk or
//! the ticket at `/api/public/tickets/…`.
mod texts;

use runique::{axum::extract::Request, prelude::*};

use super::rendered;
use base::common::writing::format::is_discord_id;
use frontend::{is_preview_crawler, serve_link_preview};
use pages_core::dashboard::shared::writing::translated_texts::{Texts, texts};

const TEMPLATE: &str = "pages/support.html";
/// A token is a part of an address: never this long.
const LONGEST_TOKEN: usize = 256;

/// What the script says.
const SAID: &[&str] = &[
    "common_copy",
    "e1_tickets_status_archived",
    "e1_tickets_status_claimed",
    "e1_tickets_status_closed",
    "e1_tickets_status_open",
    "e1_tickets_status_pending",
    "e1_tickets_status_rejected",
    "pub_ticket_create_failed",
    "pub_ticket_created",
    "pub_ticket_load_failed",
    "pub_ticket_not_found",
    "pub_ticket_reply_failed",
    "pwp_copied",
];

#[derive(Deserialize)]
pub struct GuildInPath {
    guild_id: String,
}

#[derive(Deserialize)]
pub struct TokenInPath {
    token: String,
}

/// What `pages/support.html` shows.
#[derive(Serialize)]
struct SupportPage {
    /// `new` with a server's id as `key`, `track` with a ticket's token.
    mode: &'static str,
    key: String,
    said: Texts,
    text: Texts,
}

/// `/support/{guild_id}`.
pub async fn new_ticket(
    Path(GuildInPath { guild_id }): Path<GuildInPath>,
    request: Request,
) -> Response {
    if !is_discord_id(&guild_id) {
        return StatusCode::NOT_FOUND.into_response();
    }
    show_support("new", guild_id, request).await
}

/// `/support/track/{token}`.
pub async fn tracked_ticket(
    Path(TokenInPath { token }): Path<TokenInPath>,
    request: Request,
) -> Response {
    if token.is_empty() || token.len() > LONGEST_TOKEN {
        return StatusCode::NOT_FOUND.into_response();
    }
    show_support("track", token, request).await
}

async fn show_support(mode: &'static str, key: String, request: Request) -> Response {
    if is_preview_crawler(request.headers()) {
        return serve_link_preview(request).await;
    }
    let page = SupportPage {
        mode,
        key,
        said: texts(SAID),
        text: texts(texts::TEXTS),
    };
    rendered(request, TEMPLATE, "support", &page).await
}
