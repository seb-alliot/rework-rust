//! What the page has the bot change, which checks the rights by itself.
mod links;
mod members;

use runique::{http::request::Request as Page, prelude::*};

use super::{Answer, LinkedChannelsPage, NAME, PART, PATH, WINDOW_TEXTS, load};
use base_bot::relay::Refusal;
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::{Visit, render_page};
use tools::{
    answers::refusal_texts,
    forms::htmx_forms::{is_from_htmx, refused, saved_form, why_refused, with_failure_message},
    page::page_links::link_to,
    writing::kept_texts::kept_texts,
};

pub use links::{link_channels, remove, save, switch};
pub use members::{add_member, change_member, invite, remove_member};

/// The list, beside what the form of a window asked for.
const ANSWER: &str = "pages/dashboard/integrations/_linked_channels_answer.html";

/// The form `F` of `request`, or why it is refused.
async fn sent_form<F: RuniqueForm>(request: &Page, name: &'static str) -> Result<F, Failure> {
    let form = request.form::<F>(name);
    match ValidationForm::try_form(form, request).await {
        Ok(form) => Ok(form.into_form()),
        Err(form) => Err(why_refused(form.forms())),
    }
}

/// The link of the address, in the bot's API.
fn path_of(request: &Page, end: &str) -> String {
    let id = request.get_path("link_id").unwrap_or_default();
    format!("{PATH}/{}{end}", urlencoding::encode(id))
}

fn told(refusal: Refusal) -> Failure {
    refusal_texts::refused_by_bot(refusal)
}

fn here(visit: &Visit) -> String {
    link_to(visit.guild_id(), PATH)
}

async fn show_failure(
    visit: &Visit,
    request: &Page,
    failure: Failure,
) -> Result<Response, Failure> {
    Ok(refused(request, failure, &here(visit)).await)
}

/// The page, opened again without htmx.
async fn opened_again(visit: &Visit, request: &Page, said: Option<&str>) -> Response {
    if let Some(said) = said {
        success!(request.notices => said);
    }
    Redirect::to(&here(visit)).into_response()
}

/// The list as it is now, in its place.
async fn listed(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    said: Option<&str>,
) -> Result<Response, Failure> {
    if !is_from_htmx(&request.headers) {
        return Ok(opened_again(visit, &request, said).await);
    }
    let Some((_, page, _)) = load(engine, visit, &request.headers).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let part = render_page(request, PART, None, NAME, &page);
    Ok(match said {
        Some(said) => with_failure_message(part, said),
        None => saved_form(part),
    })
}

/// The window of the link of the address as it is now, closed once there is no such
/// link, and the list behind it.
async fn redraw_link_window(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    keeps_addition: bool,
    said: &str,
) -> Result<Response, Failure> {
    if !is_from_htmx(&request.headers) {
        return Ok(opened_again(visit, &request, Some(said)).await);
    }
    let Some((_, page, links)) = load(engine, visit, &request.headers).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = request.get_path("link_id");
    let mut answer = Answer::default();
    match links.iter().find(|link| Some(link.id.as_str()) == id) {
        Some(link) => {
            let mut config = link.config(visit).await;
            config.keeps_addition = keeps_addition;
            answer.config = Some(config);
        }
        None => answer.closes_window = true,
    }
    Ok(with_failure_message(
        beside_list(request, page, answer),
        said,
    ))
}

/// `answer`, and the list as it is now.
async fn answered(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    answer: Answer,
    said: &str,
) -> Result<Response, Failure> {
    if !is_from_htmx(&request.headers) {
        // An invitation is shown once: the page opened again can't hold it.
        if let Some(url) = &answer.server_invite {
            info!(request.notices => url);
        }
        return Ok(opened_again(visit, &request, Some(said)).await);
    }
    let Some((_, page, _)) = load(engine, visit, &request.headers).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    Ok(with_failure_message(
        beside_list(request, page, answer),
        said,
    ))
}

fn beside_list(mut request: Page, mut page: LinkedChannelsPage, mut answer: Answer) -> Response {
    page.is_beside = true;
    answer.text = Some(kept_texts(WINDOW_TEXTS));
    request.context.insert(NAME, &page);
    render_page(request, ANSWER, None, "answer", &answer)
}
