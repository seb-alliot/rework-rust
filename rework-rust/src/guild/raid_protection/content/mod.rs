//! The images, the files and the scams a server refuses.
pub mod file_rules;
pub mod scams;
mod text_reading;
pub mod vision;

pub use text_reading::text_in;

/// What that many servers saw is refused on all of them. Fewer could be a trap set in a
/// channel the members use.
// Bot: scamDatasetService.ts, `GLOBAL_PROMOTION_GUILDS`.
const ENOUGH_SERVERS: u64 = 3;
