//! The cases of the cell, and those of the network.
pub mod case_bin;
pub mod case_changes;
pub mod case_documents;
pub mod case_follow_up;
pub mod case_list;
pub mod case_notes;
mod case_plans;
pub(super) mod case_record;
pub mod case_tasks;
mod crisis;
pub mod erasure;
pub mod help_sent;
pub mod network_cases;
pub mod network_changes;
pub mod network_referents;
pub mod new_case;
pub mod opened_case;
pub(super) mod openings;
pub mod printing;
pub(super) mod shown_case;
mod whole_case;

use runique::prelude::Deserialize;

pub use case_plans::apply_plan;

/// The case an address names.
#[derive(Deserialize)]
pub struct CaseInPath {
    pub(super) case_id: String,
}
