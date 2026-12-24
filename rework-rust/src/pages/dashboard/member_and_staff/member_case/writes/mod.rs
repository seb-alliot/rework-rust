//! What is written from the file of a member. The page is drawn again as it was;
//! the window over another page reads its file again by itself (`member_case.js`).
mod deeds;
mod opened_case;

use runique::{http::request::Request as Page, prelude::*};

use super::{Asked, show};
use base::common::web::response::Failure;
use opened_case::{Place, ROOT, Said};
use pages_core::dashboard::shared::{
    answers::route_answers::query_in,
    forms::htmx_forms::{
        is_from_htmx, leaving_for, moved_to, refused, saying_partly, with_failure_message,
    },
    page::member_visit::Visit,
};

pub use deeds::{
    adjust_reputation, ask_verification, change_report, link_account, moderate, reset_reputation,
    unlink_account, write_note,
};
pub use opened_case::OpenedCase;

/// The file as it is once written, or why it isn't.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    place: Place,
    written: Result<Said, Failure>,
) -> Result<Response, Failure> {
    let page = place.address();
    let said = match written {
        Ok(said) => said,
        Err(why) => return Ok(refused(&request, why, &page).await),
    };
    let is_in_window = super::is_in_window(&request.headers)
        || request
            .headers
            .get("hx-target")
            .is_some_and(|target| target != ROOT);
    if !is_from_htmx(&request.headers) {
        // Said by the page that opens.
        match said {
            Said::Nothing => {}
            Said::Done(said) => {
                success!(request.notices => said);
            }
            Said::Partly(said) => {
                warning!(request.notices => said);
            }
        }
        return Ok(leaving_for(&request, &page));
    }
    let answer = if is_in_window {
        StatusCode::NO_CONTENT.into_response()
    } else {
        let Query(asked) = query_in::<Asked>(&format!("/?{}", place.query))?;
        let part = show(engine, visit, request, place.id, place.tab, asked).await?;
        moved_to(part, &page)
    };
    Ok(match said {
        Said::Nothing => answer,
        Said::Done(said) => with_failure_message(answer, &said),
        Said::Partly(said) => saying_partly(answer, &said),
    })
}
