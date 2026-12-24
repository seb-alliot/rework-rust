//! What the tabs change, but for the shop: the settings, the items and the players.
mod items_and_players;
mod settings;

use runique::{http::request::Request as Page, prelude::*};

use super::{Asked, PATH, show};
use base::common::web::response::Failure;
use pages_core::dashboard::{
    economy::page_writes::{Said, answer_at_once},
    shared::{
        forms::htmx_forms::moved_to,
        page::{member_visit::Visit, opened_page::OpenedPage},
    },
};

pub use items_and_players::{
    change_prices, delete_item, give_item, save_item, save_player, take_item,
};
pub use settings::{save_black_market, save_pace, save_settings, start_over, switch};

const SAVED: &str = "api_ok_update_economy_config";

/// What a change does of what the address opens: an item, a player, an offer.
#[derive(Clone, Copy, PartialEq)]
pub enum Then {
    Stays,
    Closes,
}

/// The tab the change was sent from, which says what is `done`; or why it was refused.
pub async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    done: Result<Said, Failure>,
    then: Then,
) -> Result<Response, Failure> {
    let mut opened = OpenedPage::of(visit, &request, PATH);
    let is_closed = done.is_ok() && then == Then::Closes;
    let mut asked: Asked = opened.asked();
    if is_closed {
        asked = asked.closed();
        opened = opened.asking(&asked.search());
    }
    let (said, failure) = match done {
        Ok(said) => (said, None),
        Err(failure) => (Said::default(), Some(failure)),
    };
    if let Some(answer) = answer_at_once(&request, &opened, failure, &said.in_short()).await {
        return Ok(answer);
    }
    let address = opened.address();
    let part = show(engine, visit, request, &opened.tab, asked).await?;
    let part = said.over(part);
    Ok(if is_closed {
        moved_to(part, &address)
    } else {
        part
    })
}
