//! What the pages of this section and of the section « general » have written, by the bot
//! or by one of our routes, with `shared::htmx_forms`.
use runique::{
    axum::body::to_bytes,
    prelude::{
        serde_json::{Value, from_slice},
        *,
    },
};

use crate::{
    bot::relay::Refusal,
    common::response::Failure,
    pages::dashboard::shared::{member_visit::Visit, refusal_texts, translated_texts::text},
};

/// The largest answer read from a route that writes.
const LARGEST_ANSWER: usize = 4 * 1024 * 1024;

/// What the bot answers at `path` of the server's API, or its refusal in its own words.
pub(in crate::pages::dashboard) async fn ask_bot(
    visit: &Visit,
    method: Method,
    path: &str,
    body: &Value,
) -> Result<Value, Failure> {
    visit
        .send_to_bot(method, path, body)
        .await
        .map_err(from_bot)
}

pub(in crate::pages::dashboard) fn from_bot(refusal: Refusal) -> Failure {
    Failure::refused(refusal.status, &refusal_texts::why(refusal))
}

/// What one of our routes answers once it has written, or its refusal. It takes the
/// time it needs, unlike what `route_answers` reads: a write isn't cut halfway. The
/// call is put on the heap for the reason given there.
pub(in crate::pages::dashboard) fn written_by(
    answer: impl Future<Output = impl IntoResponse>,
) -> impl Future<Output = Result<Value, Failure>> {
    let answer = Box::pin(answer);
    async move {
        let answer = answer.await.into_response();
        let status = answer.status();
        let body = to_bytes(answer.into_body(), LARGEST_ANSWER).await;
        let said = body
            .ok()
            .and_then(|body| from_slice::<Value>(&body).ok())
            .unwrap_or_default();
        if status.is_success() {
            Ok(said)
        } else {
            Err(Failure::Refused(status, said))
        }
    }
}

/// What to tell the member of `failure`, for a page drawn again as it is saved.
pub(super) async fn why(failure: Failure) -> String {
    let said = match written_by(async move { failure }).await {
        Err(Failure::Refused(_, said)) => said,
        _ => Value::Null,
    };
    said["error"]
        .as_str()
        .map_or_else(|| text("save_failed"), str::to_string)
}
