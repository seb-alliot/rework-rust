//! What the forms of the console change. Our own routes and the bot's hold the rights,
//! the limits, the journal and the refusals: a handler calls one, then the page is drawn
//! again as it is now. `live_parts.js` puts the parts that changed in their place, for
//! the forms with `data-answers-parts`.
//!
//! A button without anything to fill in sends the form `console-action` of
//! `layouts/administration.html`, with its own `formaction`.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Map, Value},
        *,
    },
    serde::de::DeserializeOwned,
};

use crate::visit::Visit;
use base_web::response::Failure;
use dashboard_frame::economy::page_writes::answer_of_write;
use form_shared::settings_parts::field_text;
use tools::{
    answers::route_answers::path_with,
    forms::htmx_forms::{check_action, is_from_htmx, refused, with_failure_message},
    writing::translated_texts::text,
};

/// What a change says once it is made, empty for nothing, or why it was refused.
pub type Written = Result<String, Failure>;

/// The answer to a change: the page `draw` shows, which says it. Refused, the page at
/// `address` stays as it is and says why.
pub async fn drawn_again<F: Future<Output = Response>>(
    visit: Visit,
    request: &Page,
    address: &str,
    written: Written,
    draw: impl FnOnce(Visit) -> F,
) -> Response {
    let said = match written {
        Ok(said) => said,
        Err(failure) => return refused(request, failure, address).await,
    };
    if !is_from_htmx(&request.headers) {
        if !said.is_empty() {
            success!(request.notices => said);
        }
        return Redirect::to(address).into_response();
    }
    // The page is a large future.
    let page = Box::pin(draw(visit)).await;
    if said.is_empty() {
        page
    } else {
        with_failure_message(page, &said)
    }
}

/// The same for a page that has nothing to draw again: it only says it.
pub async fn only_said(request: &Page, address: &str, written: Written) -> Response {
    match written {
        Err(failure) => refused(request, failure, address).await,
        Ok(said) if is_from_htmx(&request.headers) => {
            with_failure_message(StatusCode::NO_CONTENT.into_response(), &said)
        }
        Ok(said) => {
            success!(request.notices => said);
            Redirect::to(address).into_response()
        }
    }
}

/// What `route`, the call of one of our routes, answers to a change. It is a large
/// future: it goes on the heap as it is received.
pub fn answer_of_route(
    route: impl Future<Output = impl IntoResponse>,
) -> impl Future<Output = Result<Value, Failure>> {
    answer_of_write(Box::pin(route))
}

/// The same for a button without anything to fill in.
pub fn done_by(
    request: &Page,
    route: impl Future<Output = impl IntoResponse>,
) -> impl Future<Output = Result<Value, Failure>> {
    let route = Box::pin(route);
    async move {
        check_action(request).await?;
        answer_of_write(route).await
    }
}

/// What the route or the bot says of a change, already written.
pub fn said_by(answer: &Value) -> String {
    let said = answer.get("message").and_then(Value::as_str);
    said.unwrap_or_default().to_string()
}

/// Why a change was refused, for a page that says it by itself.
pub fn why_of(failure: &Failure) -> String {
    let why = match failure {
        Failure::Refused(_, said) => said.get("error").and_then(Value::as_str),
        _ => None,
    };
    why.map_or_else(|| text("api_err_server"), str::to_string)
}

/// The fields `names` of `form`, as a route reads them.
pub fn texts_of(form: &Forms, names: &[&str]) -> Map<String, Value> {
    let sent = names.iter().map(|name| {
        let text = field_text(form, name).to_string();
        ((*name).to_string(), Value::String(text))
    });
    sent.collect()
}

/// What a route reads as `{name}` in its address, when the page's has it too.
pub fn same_in_address<T: DeserializeOwned>(
    request: &Page,
    name: &str,
) -> Result<Path<T>, Failure> {
    path_with(name, request.get_path(name).unwrap_or_default())
}

/// `{name}` of the address, for the path of a route of the bot.
pub fn part_of_address(request: &Page, name: &str) -> String {
    runique::urlencoding::encode(request.get_path(name).unwrap_or_default()).into_owned()
}

/// Has the bot do what a button without anything to fill in asks, at `path` of its API.
pub async fn done_by_bot(
    visit: &Visit,
    request: &Page,
    method: Method,
    path: &str,
    body: &Value,
) -> Result<Value, Failure> {
    check_action(request).await?;
    visit.send_to_bot(method, path, body).await
}
