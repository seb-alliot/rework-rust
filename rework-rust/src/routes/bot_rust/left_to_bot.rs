//! What no other route answers: the bot for the rest of `/api`, the Svelte
//! dashboard for the rest of the pages.
use super::closed_to_browsers;
use crate::{bot::relay::forward_to_bot, frontend::serve_browser_request};
use runique::prelude::*;

pub fn routes() -> Routes {
    urlpatterns! {
        // What this server asks the bot itself: never relayed for a browser.
        "/api/internal/{*path}" => any(closed_to_browsers), name = "bot_internal",
        "/api/{*path}" => any(forward_to_bot), name = "bot_api",
        "/.well-known/{*path}" => get(forward_to_bot), name = "bot_well_known",

        "/" => get(crate::pages::last_server::last_server), name = "dashboard",
        // The websites: a server's own pages (`/{guild_id}/news`) would
        // otherwise take a website named `news`.
        "/s/{*path}" => get(serve_browser_request), name = "community_sites",
    }
    .merge(rest_of_the_pages())
}

/// A fallback, not a `/{*path}` route: axum refuses to start with one next to
/// a route whose first segment is a parameter. `get` keeps answering the other
/// methods 405 with `Allow`. Only one router of the application may have one.
fn rest_of_the_pages() -> Router {
    Router::new().fallback(get(serve_browser_request))
}
