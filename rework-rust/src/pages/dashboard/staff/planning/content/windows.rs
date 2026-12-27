//! What opens over the planning beside what it shows.
use runique::prelude::*;

use crate::{
    forms::CallsForm,
    team_times::{availability::ShownAvailability, date_polls::ShownPolls},
};

/// What opens over the planning and asks for more than it shows.
#[derive(Serialize)]
pub(super) struct Windows {
    pub(super) calls: Option<CallsForm>,
    pub(super) polls: Option<ShownPolls>,
    pub(super) availability: Option<ShownAvailability>,
}

/// The month in an image: `poster.js` draws it.
#[derive(Serialize)]
pub(super) struct Poster {
    /// `2026-12`
    pub(super) month: String,
    pub(super) reads: String,
    pub(super) has_giveaways: bool,
}
