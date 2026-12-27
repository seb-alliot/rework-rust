//! What a page says when the bot refuses it something, as `lib/api/errors.ts`: the
//! text of a known code, else the bot's own message, else that of the status.
use runique::{prelude::*, translation::current_lang};

use super::refusal_codes;
use crate::writing::translated_texts::text;
use base_bot::{presence, relay::Refusal};
use base_web::response::Failure;

/// A failure whose message, in French, only repeats that something failed.
const UNSORTED: &str = "internal_error";

/// Why the bot refused.
pub fn refusal_text(refusal: Refusal) -> String {
    let code = refusal.code.as_deref();
    if let Some(said) = code.and_then(|code| refusal_codes::text_of(code, refusal.params.as_ref()))
    {
        return said;
    }
    // One of ours, for what the bot didn't give it.
    if matches!(refusal.status.as_u16(), 502..=504)
        && code.is_none()
        && refusal.message.is_none()
        && presence::is_silent()
    {
        return presence::why_refused();
    }
    // Its answer isn't what the page reads: nothing was said of a refusal.
    if refusal.status == StatusCode::BAD_GATEWAY && code.is_none() && refusal.message.is_none() {
        return text("api_err_parse");
    }
    let is_readable = code != Some(UNSORTED) || current_lang().code() == "fr";
    refusal
        .message
        .filter(|_| is_readable)
        .unwrap_or_else(|| of_status(refusal.status))
}

fn of_status(status: StatusCode) -> String {
    text(match status.as_u16() {
        401 => "api_err_unauthorized",
        403 => "api_err_forbidden",
        404 => "api_err_not_found",
        409 => "api_err_conflict",
        429 => "api_err_rate_limited",
        502..=504 => "api_err_unavailable",
        500.. => "api_err_server",
        _ => "api_err_client",
    })
}

/// The same, as a handler gives it back.
pub fn refused_by_bot(refusal: Refusal) -> Failure {
    refused_saying(refusal, refusal_text)
}

/// The same in the words of the page: `text_of` the refusal.
pub fn refused_saying(refusal: Refusal, text_of: impl FnOnce(Refusal) -> String) -> Failure {
    let (status, code) = (refusal.status, refusal.code.clone());
    Failure::refused_with(status, &text_of(refusal), code.as_deref())
}

/// The bot took too long.
pub fn too_long() -> String {
    text("api_err_timeout")
}
