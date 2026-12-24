//! What the pages of this section have the bot do, with `shared::htmx_forms`.
use runique::prelude::{serde_json::Value, *};

use crate::{
    bot::relay::Refusal,
    common::response::Failure,
    pages::dashboard::shared::{member_visit::Visit, refusal_texts},
};

/// What the bot answers at `path` of the server's API, or its refusal in its own words.
pub(super) async fn ask_bot(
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
pub(super) fn refused_by(refusal: Refusal) -> Failure {
    Failure::refused(refusal.status, &refusal_texts::why(refusal))
}
