//! What no other route answers: the bot for the rest of `/api` and for the websites; then
//! the public files, and the pages whose server is missing.
use base_bot::relay::forward_to_bot;
use dashboard_frame::{last_server::unanswered, not_found::page};
use frontend::serve_website;
use runique::prelude::*;

pub fn routes() -> Routes {
    urlpatterns! {
        // What this server asks the bot itself: never relayed for a browser.
        "/api/internal/{*path}" => any(closed_to_browsers), name = "bot_internal",
        "/api/{*path}" => any(forward_to_bot), name = "bot_api",
        "/.well-known/{*path}" => get(forward_to_bot), name = "bot_well_known",

        // The websites: a server's own pages (`/{guild_id}/news`) would
        // otherwise take a website named `news`.
        "/s/{*path}" => get(serve_website), name = "community_sites",
    }
    .merge(remaining_pages())
}

/// A fallback, not a `/{*path}` route: axum refuses to start with one next to
/// a route whose first segment is a parameter. `page` keeps answering the other
/// methods 405 with `Allow`. Only one router of the application may have one.
fn remaining_pages() -> Router {
    Router::new().fallback(page(unanswered))
}

/// `/api/internal/*` is for this server only. A browser asking for one is told
/// there is nothing, instead of being relayed.
async fn closed_to_browsers() -> StatusCode {
    StatusCode::NOT_FOUND
}
