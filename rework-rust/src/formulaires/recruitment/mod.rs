//! The forms candidates fill in and what is decided of an application:
//! `/dashboard/{guild_id}/recruitment`. The `action` of a decision comes from
//! the `data-body` of the page.
mod approved_candidate;
mod form_changes;
mod new_form;
mod refusal;

pub use approved_candidate::ApprovedCandidate;
pub use form_changes::FormChanges;
pub use new_form::NewForm;
pub use refusal::Refusal;
