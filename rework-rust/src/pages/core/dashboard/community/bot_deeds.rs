//! What the pages of this section have the bot do, with `shared::forms::htmx_forms`.
use runique::prelude::{serde_json::Value, *};

use crate::dashboard::shared::{answers::refusal_texts, page::member_visit::Visit};
use base::{bot::relay::Refusal, common::web::response::Failure};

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

/// Why the bot, or one of our routes, refused.
pub fn refused_by(refusal: Refusal) -> Failure {
    Failure::refused(refusal.status, &refusal_texts::refusal_text(refusal))
}
