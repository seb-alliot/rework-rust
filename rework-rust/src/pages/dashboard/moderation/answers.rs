//! What the pages of this section answer to what is written from them, with
//! `shared::htmx_forms`.
use crate::{
    bot::relay::Refusal, common::response::Failure, pages::dashboard::shared::refusal_texts,
};

/// What the bot refused, in its own words.
pub(super) fn from_bot(refusal: Refusal) -> Failure {
    let status = refusal.status;
    Failure::refused(status, &refusal_texts::why(refusal))
}
