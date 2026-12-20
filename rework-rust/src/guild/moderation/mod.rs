//! The moderation of a server, as its dashboard shows it.
pub mod regulation;
pub mod reports;
pub mod sanctions;
pub mod tables;

/// The most sanctions, and reports, sent at once.
const MAX: u64 = 200;
