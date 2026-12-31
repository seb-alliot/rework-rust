//! `/w/{token}` and `/w/s/{guild_id}`: the year of a member told to whoever has
//! their link, and the one of a server that opened it to everyone. The script
//! reads them at `/api/public/wrapped/…` and plays them.
mod said;
mod server_said;
mod texts;

use runique::{axum::extract::Request, prelude::*};

pub use self::{said::SAID, texts::TEXTS};
use super::rendered;
use base_writing::format::is_discord_id;
use frontend::link_preview;
use tools::writing::{kept_texts::kept_texts, translated_texts::Texts};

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
    said: &'static Texts,
    text: &'static Texts,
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
    let request = match link_preview(request).await {
        Ok(preview) => return preview,
        Err(request) => *request,
    };
    let page = WrappedPage {
        mode,
        key,
        said: kept_texts(SAID),
        text: kept_texts(TEXTS),
    };
    rendered(request, TEMPLATE, "wrapped", &page).await
}
