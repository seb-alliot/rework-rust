//! What the page changes and sends: `guild::outgoing_webhooks` writes it all, and checks
//! the rights by itself.
mod attempts;
mod webhooks;

use runique::{http::request::Request as Page, prelude::*};

use super::{Asked, PATH, show};
use base::common::web::response::Failure;
use dashboard_frame::visit::member_visit::Visit;
use tools::{
    forms::htmx_forms::{is_from_htmx, moved_to, refused, saying_failed, with_failure_message},
    page::page_links::link_to,
};

pub use attempts::{send_again, test};
pub use webhooks::{create, remove, reveal, rotate, save, switch};

/// The part of the page, once the form is taken.
const PAGE_PART: &str = "#outgoing-webhooks";

/// The address of the page as `asked`.
fn here(visit: &Visit, asked: &Asked) -> String {
    asked.address(&link_to(visit.guild_id(), PATH))
}

async fn show_failure(
    visit: &Visit,
    request: &Page,
    failure: Failure,
    asked: &Asked,
) -> Result<Response, Failure> {
    Ok(refused(request, failure, &here(visit, asked)).await)
}

/// The page as it is now, for htmx; else it is opened again. Says whether it went
/// well.
async fn show_page_again(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: &Asked,
    (is_well, said): (bool, String),
) -> Result<Response, Failure> {
    let here = here(visit, asked);
    if !is_from_htmx(&request.headers) {
        if is_well {
            success!(request.notices => said);
        } else {
            runique::error!(request.notices => said);
        }
        return Ok(Redirect::to(&here).into_response());
    }
    let part = moved_to(show(engine, visit, request, asked, None).await?, &here);
    Ok(if is_well {
        with_failure_message(part, &said)
    } else {
        saying_failed(part, &said)
    })
}
