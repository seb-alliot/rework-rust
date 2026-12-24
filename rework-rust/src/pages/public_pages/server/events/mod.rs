//! What the Events module opens to anyone: the tree of a tournament and a quiz.
//! These pages have a header of their own instead of the frame of the others.
pub mod quiz;
pub mod tournament;

use runique::prelude::*;

use super::Notice;
use base::bot::relay::Refusal;
use pages_core::dashboard::shared::writing::translated_texts::text;

/// What says where an event is.
#[derive(Serialize)]
struct Header {
    server: String,
    server_icon: Option<String>,
    title: String,
    /// `live`, `over`, or nothing.
    state: &'static str,
}

/// What the page says without the event: `lost` for one that isn't there,
/// `failed` when it can't be read; each a title and a text.
fn notice_of(
    refusal: &Refusal,
    icon: &'static str,
    lost: (&str, &str),
    failed: (&str, &str),
) -> Notice {
    if refusal.status == StatusCode::NOT_FOUND {
        Notice::new(icon, text(lost.0), text(lost.1))
    } else {
        Notice::failure(text(failed.0), text(failed.1))
    }
}

/// `live`, `over`, or nothing for the others.
fn state_of(status: &str) -> &'static str {
    match status {
        "ONGOING" => "live",
        "COMPLETED" => "over",
        _ => "",
    }
}
