//! The moderation of a server, as its dashboard shows it.
pub mod admin_lock;
pub mod applied_sanctions;
pub mod asked_verifications;
pub mod ban_appeals;
pub mod bot_invitations;
pub mod bot_texts;
pub mod formulaires;
pub mod given_sanctions;
pub mod regulation;
pub mod repeat_offences;
mod routes;
pub mod written_reports;

pub use routes::routes;

/// The most sanctions, and reports, sent at once.
const MAX: u64 = 200;
