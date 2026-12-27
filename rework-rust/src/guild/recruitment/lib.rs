//! `/api/dashboard/guilds/{guild_id}/recruitment`: who applied to join the
//! staff, the Discord panels telling which positions are open, and who may
//! tutor a newcomer.
//!
//! Deciding on a candidature, deleting one and writing a panel stay with the
//! bot: each of them posts on Discord. The forms are in `recruitment_forms`.
pub mod auto_refusal;
pub mod candidatures;
pub mod eligible_tutors;
pub mod formulaires;
mod routes;
pub mod settings;
pub mod status_panels;

pub use routes::routes;
