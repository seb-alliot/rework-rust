//! What the tabs of the game change. Their routes hold the rights, the limits and
//! the refusals.
mod line_buttons;
mod players;
mod saving;
mod tower_floors;

use runique::{http::request::Request as Page, prelude::*};

use super::{Asked, PATH, show};
use base_web::response::Failure;
use dashboard_frame::{
    economy::page_writes::{Said, answer_at_once},
    visit::{member_visit::Visit, opened_page::OpenedPage},
};
use saving::save_one;
use tools::forms::htmx_forms::moved_to;
use tower_floors::{preview_floor, simulate_climbs};

pub use line_buttons::run_line_button;
pub use players::{
    change_difficulty, give_title, import_bestiary, remove_from_guild, save_book_reward,
    save_guild, start_season, take_title_back,
};

/// What a change does of the form the address opens.
#[derive(Clone, Copy, PartialEq)]
enum Then {
    Stays,
    Closes,
}

type Done = Result<Said, Failure>;

/// `POST /rpg/{what}/save`
pub async fn save(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let what = request.get_path("what").unwrap_or_default();
    match what {
        "tower-preview" => return Ok(preview_floor(&visit, request).await),
        "tower-simulation" => return Ok(simulate_climbs(&visit, request).await),
        _ => {}
    }
    let then = match what {
        // Its settings are beside the form of a boss, which may be open.
        "raid" | "tower-floors" | "clan-tower-floors" => Then::Stays,
        _ => Then::Closes,
    };
    let Some(done) = save_one(&visit, &request, what).await else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    answer(&engine, &visit, request, done, then).await
}

fn named<'a>(request: &'a Page, name: &str) -> &'a str {
    request.get_path(name).unwrap_or_default()
}

/// The tab the change was sent from, which says what became of it.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    done: Done,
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
