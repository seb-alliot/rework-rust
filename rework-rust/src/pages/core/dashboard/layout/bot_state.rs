//! The banner over the dashboard while the bot doesn't answer, as
//! `BackendDownBanner.svelte`: here, what doesn't need the bot goes on.
use runique::{http::request::Request as Page, prelude::*};

use crate::dashboard::shared::{page::member_visit::render_page, writing::translated_texts::text};
use base::bot::presence;

const TEMPLATE: &str = "includes/bot_state.html";

#[derive(Serialize)]
pub struct BotState {
    is_silent: bool,
    /// The page asks again as soon as it is open.
    is_uncertain: bool,
    title: String,
    description: String,
    retry: String,
}

impl BotState {
    /// As last known: a page doesn't wait for the bot to say it.
    pub fn known() -> Self {
        Self {
            is_silent: presence::is_silent(),
            is_uncertain: presence::is_uncertain(),
            title: text("backend_down_title"),
            description: text("bot_down_desc"),
            retry: text("backend_down_retry"),
        }
    }
}

/// `GET /dashboard/bot-state?shown=`: the banner, or nothing in its place. 204 when
/// the page, which says whether it shows it (`yes`), has nothing to change.
pub async fn bot_state(request: Page) -> Response {
    presence::refresh().await;
    let state = BotState::known();
    let is_shown = request.get_query("shown") == Some("yes");
    if is_shown == state.is_silent {
        return StatusCode::NO_CONTENT.into_response();
    }
    render_page(request, TEMPLATE, None, "bot_state", &state)
}
