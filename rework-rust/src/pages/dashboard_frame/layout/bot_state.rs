//! The banner over the dashboard while the bot doesn't answer, or refuses everything
//! because its instance is blocked. What doesn't need the bot goes on.
use runique::{http::request::Request as Page, prelude::*};

use crate::visit::member_visit::render_page;
use base_bot::presence;
use tools::writing::translated_texts::{text, text_with};

const TEMPLATE: &str = "includes/bot_state.html";

#[derive(Serialize)]
pub struct BotState {
    /// `silent`, `blocked`, or empty when all is well.
    trouble: &'static str,
    /// The page asks again as soon as it is open.
    is_uncertain: bool,
    title: String,
    description: String,
    /// Why the instance is blocked, if it was said.
    reason: String,
    retry: String,
}

impl BotState {
    /// As last known: a page doesn't wait for the bot to say it.
    pub fn known() -> Self {
        let state = Self {
            trouble: "",
            is_uncertain: presence::is_uncertain(),
            title: text("backend_down_title"),
            description: text("bot_down_desc"),
            reason: String::new(),
            retry: text("backend_down_retry"),
        };
        if presence::is_silent() {
            return Self {
                trouble: "silent",
                ..state
            };
        }
        let Some(block) = presence::block() else {
            return state;
        };
        let reason = block.reason.filter(|reason| !reason.trim().is_empty());
        Self {
            trouble: "blocked",
            title: text("instance_blocked_title"),
            description: text("instance_blocked_desc"),
            reason: reason.map_or_else(String::new, |reason| {
                text_with("instance_blocked_reason", &[("reason", &reason)])
            }),
            ..state
        }
    }
}

/// `GET /dashboard/bot-state?shown=`: the banner, or nothing in its place. 204 when
/// the page, which says the trouble it shows, has nothing to change.
pub async fn bot_state(request: Page) -> Response {
    presence::refresh().await;
    let state = BotState::known();
    if request.get_query("shown").unwrap_or_default() == state.trouble {
        return StatusCode::NO_CONTENT.into_response();
    }
    render_page(request, TEMPLATE, None, "bot_state", &state)
}
