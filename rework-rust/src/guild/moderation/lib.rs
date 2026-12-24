//! The moderation of a server, as its dashboard shows it.
pub mod admin_lock;
pub mod ban_appeals;
pub mod formulaires;
pub mod given_sanctions;
pub mod regulation;
pub mod repeat_offences;
mod routes;
pub mod written_reports;

pub use routes::routes;

/// The most sanctions, and reports, sent at once.
const MAX: u64 = 200;
