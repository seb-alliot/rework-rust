//! `/w/{token}` and `/w/s/{guild_id}`: the year of a member told to whoever has
//! their link, and the one of a server that opened it to everyone. The script
//! reads them at `/api/public/wrapped/…` and plays them.
mod said;
mod texts;

use runique::{axum::extract::Request, prelude::*};

pub use self::{said::SAID, texts::TEXTS};
use super::rendered;
use base::common::writing::format::is_discord_id;
use frontend::{is_preview_crawler, serve_link_preview};
use pages_core::dashboard::shared::writing::translated_texts::{Texts, texts};

const TEMPLATE: &str = "pages/wrapped.html";
const TOKEN_LENGTHS: std::ops::RangeInclusive<usize> = 20..=64;

#[derive(Deserialize)]
pub struct GuildInPath {
    guild_id: String,
}

#[derive(Deserialize)]
pub struct TokenInPath {
    token: String,
}

/// What `pages/wrapped.html` shows.
#[derive(Serialize)]
struct WrappedPage {
    /// `share` with a link's token as `key`, `server` with a server's id, `none` with
    /// a link that can't exist.
    mode: &'static str,
    key: String,
    said: Texts,
    text: Texts,
}

/// `/w/{token}`.
pub async fn shared_wrapped(
    Path(TokenInPath { token }): Path<TokenInPath>,
    request: Request,
) -> Response {
    if !super::is_plain(&token) || !TOKEN_LENGTHS.contains(&token.len()) {
        let mut screen = show_wrapped("none", String::new(), request).await;
        *screen.status_mut() = StatusCode::NOT_FOUND;
        return screen;
    }
    show_wrapped("share", token, request).await
}

/// `/w/s/{guild_id}`.
pub async fn server_wrapped(
    Path(GuildInPath { guild_id }): Path<GuildInPath>,
    request: Request,
) -> Response {
    if !is_discord_id(&guild_id) {
        return StatusCode::NOT_FOUND.into_response();
    }
    show_wrapped("server", guild_id, request).await
}

async fn show_wrapped(mode: &'static str, key: String, request: Request) -> Response {
    if is_preview_crawler(request.headers()) {
        return serve_link_preview(request).await;
    }
    let page = WrappedPage {
        mode,
        key,
        said: texts(SAID),
        text: texts(TEXTS),
    };
    rendered(request, TEMPLATE, "wrapped", &page).await
}
