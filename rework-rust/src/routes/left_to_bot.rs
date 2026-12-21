//! What no other route answers: the bot for the rest of `/api`, the Svelte
//! dashboard for the rest of the pages.
use crate::{
    bot::{internal::closed_to_browsers, relay::forward_to_bot},
    frontend::serve_browser_request,
};
use runique::prelude::*;

pub fn routes() -> Routes {
    urlpatterns! {
        // What this server asks the bot itself: never relayed for a browser.
        "/api/internal/{*path}" => any(closed_to_browsers), name = "bot_internal",
        "/api/{*path}" => any(forward_to_bot), name = "bot_api",

        "/" => get(serve_browser_request), name = "dashboard",
        "/{*path}" => get(serve_browser_request), name = "dashboard_page",
        "/.well-known/{*path}" => get(forward_to_bot), name = "bot_well_known",
    }
}
