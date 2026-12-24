//! What the page changes. The settings, the events and the role of a tier are
//! written here; the bot makes the roles and the channel, gives the roles, and
//! moves the points of the members, which it announces.
mod place_and_switches;
mod points;
mod tab;
mod tier_roles;

use runique::prelude::*;

use base::{bot::relay::Refusal, common::web::response::Failure};
use pages_core::dashboard::shared::{answers::refusal_texts, writing::translated_texts::text};

pub use place_and_switches::{create_channel, save_place, save_switches};
pub use points::{adjust_points, preview_decay};
pub use tab::{cancel_event, save};
pub use tier_roles::{change_roles, link_role, read_sync};

/// What the page says of an event, whatever the reason.
fn not_saved() -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &text("prg_save_error"))
}

fn told(refusal: Refusal) -> Failure {
    Failure::refused(refusal.status, &refusal_texts::refusal_text(refusal))
}
