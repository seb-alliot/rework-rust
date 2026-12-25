//! What the pages of this section answer to what is written from them, with
//! `tools::forms::htmx_forms`.
use base::{bot::relay::Refusal, common::web::response::Failure};
use tools::answers::refusal_texts;

/// What the bot refused, in its own words.
pub fn from_bot(refusal: Refusal) -> Failure {
    let status = refusal.status;
    Failure::refused(status, &refusal_texts::refusal_text(refusal))
}
