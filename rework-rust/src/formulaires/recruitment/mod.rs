//! The forms candidates fill in and what is decided of an application:
//! `/dashboard/{guild_id}/recruitment`.
mod accepted_candidate;
mod approved_candidate;
mod candidature_notes;
mod form_changes;
mod new_form;
mod recruitment_settings;
mod refusal;

pub use accepted_candidate::AcceptedCandidate;
pub use approved_candidate::ApprovedCandidate;
pub use candidature_notes::CandidatureNotes;
pub use form_changes::FormChanges;
pub use new_form::NewForm;
pub use recruitment_settings::RecruitmentSettings;
pub use refusal::Refusal;
