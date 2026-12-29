//! What the pages of this section have the bot do, with `tools::forms::htmx_forms`.
use runique::prelude::{serde_json::Value, *};

use crate::{communication::answers, visit::member_visit::Visit};
use base_bot::relay::Refusal;
use base_web::response::Failure;
/// Why the bot, or one of our routes, refused.
pub use tools::answers::refusal_texts::refused_by_bot as refused_by;

/// What the bot answers at `path` of the server's API, or its refusal in its own words.
pub async fn ask_bot(
    visit: &Visit,
    method: Method,
    path: &str,
    body: &Value,
) -> Result<Value, Failure> {
    visit
        .send_to_bot(method, path, body)
        .await
        .map_err(refused_by)
}

/// What one of our routes answers once it has written, or its refusal in the words of
/// the pages, as [`ask_bot`] gives it.
pub fn done_by(
    answer: impl Future<Output = impl IntoResponse>,
) -> impl Future<Output = Result<Value, Failure>> {
    let written = answers::written_by(answer);
    async move {
        written.await.map_err(|failure| match failure {
            Failure::Refused(status, said) => refused_by(Refusal {
                status,
                code: said["code"].as_str().map(str::to_string),
                message: said["error"].as_str().map(str::to_string),
                params: said.get("params").cloned(),
            }),
            failure => failure,
        })
    }
}
