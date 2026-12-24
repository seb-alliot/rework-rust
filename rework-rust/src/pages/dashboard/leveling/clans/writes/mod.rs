//! What the page changes. The settings, the clans and the debts are written here;
//! the bot does what touches every member: spreading them, closing a season,
//! starting over. It also counts the points given by hand.
mod clans_and_debts;
mod settings;

use runique::{http::request::Request as Page, prelude::*};

use super::{Tab, load};
use base::{bot::relay::Refusal, common::web::response::Failure};
use clans_and_debts::DEBTS;
use pages_core::dashboard::shared::{
    answers::refusal_texts,
    forms::htmx_forms::{is_from_htmx, saved_form, with_failure_message},
    page::member_visit::{Visit, render_page},
    writing::translated_texts::text,
};

pub use clans_and_debts::{act_on_all_clans, clear_debt, give_points, remove_clan, save_clan};
pub use settings::{change_settings, forget_planning, resume, save};

/// The clans, the season and the task: what changes without the settings.
pub(super) const LIVE_PARTS: &str = "pages/dashboard/leveling/_clan_live_parts.html";

/// `template`, what changed of the tab, for htmx; else the page. `said`: `None`
/// when what is shown says it.
pub(super) async fn show_page_again(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    tab: Tab,
    template: &str,
    said: Option<String>,
) -> Result<Response, Failure> {
    if !is_from_htmx(&request.headers) {
        if let Some(said) = said {
            success!(request.notices => said);
        }
        return Ok(Redirect::to(&tab.address(visit.guild_id())).into_response());
    }
    let Some((_, page)) = load(engine, visit, &request, tab).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let is_readable = match template {
        LIVE_PARTS => page.list.is_some(),
        DEBTS => page.bets.is_some(),
        _ => true,
    };
    let answer = if is_readable {
        render_page(request, template, None, "clans", &page)
    } else {
        // Done all the same: the page is read again later.
        StatusCode::NO_CONTENT.into_response()
    };
    Ok(match said {
        Some(said) => with_failure_message(answer, &said),
        None => saved_form(answer),
    })
}

fn bad_request(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &text(why))
}

fn told(refusal: Refusal) -> Failure {
    Failure::refused(refusal.status, &refusal_texts::refusal_text(refusal))
}
