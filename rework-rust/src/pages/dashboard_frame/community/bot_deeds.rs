//! What the pages of this section have the bot do, with `tools::forms::htmx_forms`.
use runique::prelude::{serde_json::Value, *};

use crate::visit::member_visit::Visit;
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
