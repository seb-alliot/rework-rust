//! The cases of the cell, and those of the network.
pub(super) mod case_record;
pub mod follow_up;
pub mod network;
pub mod new_case;
pub mod reading;
pub mod removal;

use runique::prelude::Deserialize;

pub use case_record::{Author, Done, add_events_by, mark_case_active, note_alone};
pub use follow_up::case_plans::apply_plan;

/// The case an address names.
#[derive(Deserialize)]
pub struct CaseInPath {
    pub(super) case_id: String,
}
