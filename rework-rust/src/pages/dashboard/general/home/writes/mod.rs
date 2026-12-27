//! What the page changes: its layout, those the member keeps, what they put aside in the
//! to-do list, a notification read, the time of the server. The bot changes its own
//! language: it writes its published panels again.
mod layouts;
mod todo_and_settings;

use runique::{http::request::Request as Page, prelude::*};

use super::{Asked, BLOCKS, BlocksPart, Opened, Saved, here, layout, texts::TEXTS};
use base_web::response::Failure;
use dashboard_frame::visit::{
    member_visit::{Visit, render_page},
    opened_page::OpenedPage,
};
use guild_core::access::Own;
use layouts::Panels;
use tools::{
    forms::htmx_forms::{accepted, is_from_htmx, refused, saying_failed, with_failure_message},
    writing::{kept_texts::kept_texts, translated_texts::text},
};

pub use layouts::{act_on_layout, import_layout, import_shared, keep_layout, save_layout};
pub use todo_and_settings::{
    TODO_FORM, put_task_aside, read_notification, save_language, save_timezone,
};

/// The page, under its server.
const PATH: &str = "/";

fn own_address(visit: &Visit) -> Own {
    Own(visit.member.clone())
}

/// `failure`, said with the text `name` of the page.
fn failure_with_text(name: &str, failure: &Failure) -> Failure {
    let status = match failure {
        Failure::Refused(status, _) => *status,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    };
    Failure::refused_with(status, &text(name), failure.code())
}

/// The block the address names once it is written, with what there is to say; or why it
/// was refused. `recounts`: what is left to read has changed.
async fn block_again(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    written: Result<Option<Panels>, Failure>,
    recounts: bool,
) -> Result<Response, Failure> {
    let opened_page = OpenedPage::of(visit, &request, PATH);
    let panels = match written {
        Ok(panels) => panels,
        Err(failure) => return Ok(refused(&request, failure, &opened_page.address()).await),
    };
    if !is_from_htmx(&request.headers) {
        let said = panels.map(|panels| panels.said).unwrap_or_default();
        return Ok(opened_page.again(&request, &said).await);
    }
    let Some(opened) = Opened::read(engine, visit).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let items = request.get_query("layout").map(layout::read_block_list);
    let asked = opened_page.asked::<Asked>();
    let blocks = opened.blocks(engine, visit, &asked, items.unwrap_or_default());
    let part = BlocksPart {
        blocks: blocks.await?,
        here: here(visit.guild_id()),
        summary: if recounts {
            let aside = Saved::read(engine, visit).await?.aside;
            Some(opened.waiting(engine, visit, aside).await.1)
        } else {
            None
        },
        text: kept_texts(TEXTS),
    };
    let block = render_page(request, BLOCKS, Some(&opened.shell), "home", &part);
    Ok(match panels {
        Some(panels) if panels.has_failed => saying_failed(block, &panels.said),
        Some(panels) => with_failure_message(block, &panels.said),
        None => block,
    })
}
