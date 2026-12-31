//! `/api/dashboard/guilds/{guild_id}/recruitment`: who applied to join the
//! staff, the Discord panels telling which positions are open, and who may
//! tutor a newcomer.
//!
//! The forms are in `recruitment_forms`, with what opens and closes a position.
pub mod auto_refusal;
pub mod candidatures;
mod checked_answers;
pub mod decisions;
pub mod eligible_tutors;
pub mod formulaires;
pub mod panel_changes;
pub mod received;
mod routes;
pub mod settings;
pub mod status_panels;

pub use routes::routes;
