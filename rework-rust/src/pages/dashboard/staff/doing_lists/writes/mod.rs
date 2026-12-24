//! What the pages of the lists change. Everything is written here: each route checks by
//! itself who may write in the lists.
mod cards;
mod comments;
mod lists;
mod steps;

use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{Asked, PATH, show, show_card};
use base::common::web::response::Failure;
use pages_core::dashboard::shared::{
    forms::htmx_forms::{is_from_htmx, moved_to, refused, saved_form},
    page::{
        member_visit::Visit,
        page_links::{link_to, query_of},
    },
};

pub use cards::{add_card, add_link, change_card, move_card, remove_card, remove_link};
pub use comments::{add_comment, change_comment, remove_comment};
pub use lists::{change_list, create_list, remove_list};
pub use steps::{add_step, change_step, move_step, remove_step};

fn named(request: &Page, name: &str) -> String {
    request.get_path(name).unwrap_or_default().to_string()
}

/// The card of the address, as the routes read it.
fn card_in(request: &Page) -> Value {
    json!({ "list_id": named(request, "list_id"), "item_id": named(request, "item_id") })
}

/// The page of a list; that of all of them when `id` is empty.
fn page_of(visit: &Visit, id: &str) -> String {
    let lists = link_to(visit.guild_id(), PATH);
    if id.is_empty() {
        lists
    } else {
        format!("{lists}/{}", urlencoding::encode(id))
    }
}

/// The page of the list of the address, the file of a card open on it.
fn file_of(visit: &Visit, request: &Page, card_id: &str) -> String {
    let list = page_of(visit, &named(request, "list_id"));
    format!("{list}{}", query_of(&[("card", card_id)]))
}

/// The page as it is now, its form closed; or why nothing was `written`.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    list_id: &str,
    written: Result<Value, Failure>,
) -> Result<Response, Failure> {
    let here = page_of(visit, list_id);
    match written {
        Err(failure) => Ok(refused(&request, failure, &here).await),
        Ok(_) if !is_from_htmx(&request.headers) => Ok(Redirect::to(&here).into_response()),
        Ok(_) => {
            let part = show(engine, visit, request, list_id, &Asked::default()).await?;
            Ok(moved_to(saved_form(part), &here))
        }
    }
}

/// The same for what is written in the file of the card `card_id`.
async fn card_answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    card_id: &str,
    written: Result<Value, Failure>,
) -> Result<Response, Failure> {
    let here = file_of(visit, &request, card_id);
    match written {
        Err(failure) => Ok(refused(&request, failure, &here).await),
        Ok(_) if !is_from_htmx(&request.headers) => Ok(Redirect::to(&here).into_response()),
        Ok(_) => {
            let list_id = named(&request, "list_id");
            let part = show_card(engine, visit, request, &list_id, card_id).await?;
            Ok(saved_form(part))
        }
    }
}
