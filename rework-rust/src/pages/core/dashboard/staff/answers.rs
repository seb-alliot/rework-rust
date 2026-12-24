//! What the pages of this section answer to what is written from them, with
//! `shared::forms::htmx_forms`.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Map, Value},
        *,
    },
};

use crate::dashboard::shared::{
    answers::{refusal_texts, route_answers::read_answer_or_why},
    forms::htmx_forms::why_refused,
    page::member_visit::Visit,
};
use base::{bot::relay::Refusal, common::web::response::Failure};
use form_shared::page_form::PageForm;

/// What the bot refused, in its own words.
pub fn from_bot(refusal: Refusal) -> Failure {
    let status = refusal.status;
    Failure::refused(status, &refusal_texts::refusal_text(refusal))
}

/// What the call of a route that writes answers, or why it refused.
pub fn answer_of_write(
    answer: impl Future<Output = impl IntoResponse>,
) -> impl Future<Output = Result<Value, Failure>> {
    let answer = read_answer_or_why::<Value>(answer);
    async move { answer.await.map_err(from_bot) }
}

/// The form `F` of `request`, with what the route of its change reads.
pub async fn sent_form_and_values<F: PageForm>(
    request: &Page,
) -> Result<(F, Map<String, Value>), Failure> {
    let form = request.form::<F>(F::NAME);
    let form = match ValidationForm::try_form(form, request).await {
        Ok(form) => form.into_form(),
        Err(form) => return Err(why_refused(form.forms())),
    };
    let body = form.body(&sent_fields(request));
    Ok((form, body))
}

/// Every field of a form whose token was checked.
pub fn sent_fields(request: &Page) -> StrMap {
    request.prisme.checked_data().cloned().unwrap_or_default()
}

/// What the address calls `name`.
pub fn named(request: &Page, name: &str) -> String {
    request.get_path(name).unwrap_or_default().to_owned()
}

/// The same as a part of the address of the bot.
pub fn encoded(request: &Page, name: &str) -> String {
    urlencoding::encode(request.get_path(name).unwrap_or_default()).into_owned()
}

/// Hands `body` over to the bot.
pub async fn by_bot(
    visit: &Visit,
    method: Method,
    path: &str,
    body: Map<String, Value>,
) -> Result<Value, Failure> {
    let answer = visit.send_to_bot(method, path, &Value::Object(body)).await;
    answer.map_err(from_bot)
}
