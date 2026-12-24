//! What the pages of this section answer to what is written from them, with
//! `shared::forms::htmx_forms`.
use crate::dashboard::shared::answers::refusal_texts;
use base::{bot::relay::Refusal, common::web::response::Failure};

/// What the bot refused, in its own words.
pub fn from_bot(refusal: Refusal) -> Failure {
    let status = refusal.status;
    Failure::refused(status, &refusal_texts::refusal_text(refusal))
}
