//! `/dashboard/{guild_id}/events/control/{event_id}`: following an event while
//! it is played: the questions of a quiz moved forward, the challenges solved,
//! the registrations, and the tree of a tournament. The bot runs it.
pub mod answer;
mod live_results;
mod match_dialog;
mod page_content;
mod registrations;
mod routes;
mod texts;
pub mod tournament_board;
pub mod tournament_panel;
mod writes;

use runique::{
    axum::extract::rejection::QueryRejection, http::request::Request as Page, prelude::*,
};

use base::common::web::response::Failure;
use page_content::{read_tournament, show};
use pages_core::dashboard::shared::page::{member_visit::Visit, page_links::link_to};

pub use match_dialog::{new_set, open_match};
use pages_core::dashboard::shared::page::event_address::event_in;
pub use routes::routes;
pub use writes::{change_event, clear_match, remove_registration, save_match, swap_seeds};

const TEMPLATE: &str = "pages/dashboard/moderation/event_control.html";

/// Everything under the title of the browser, for htmx.
const PART: &str = "pages/dashboard/moderation/_event_control_content.html";

/// Its place in the menu: the page of the events.
const PATH: &str = "/events";

#[derive(Default, Deserialize)]
pub struct Asked {
    tab: Option<String>,
}

fn address_of(guild_id: &str, event_id: &str) -> String {
    link_to(guild_id, &format!("/events/control/{event_id}"))
}

/// What the tab `tab` adds to the address.
fn query_of(tab: Option<&str>) -> String {
    tab.map_or_else(String::new, |tab| {
        format!("?tab={}", urlencoding::encode(tab))
    })
}

pub async fn event_control(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    show(&engine, &visit, request, asked).await
}
