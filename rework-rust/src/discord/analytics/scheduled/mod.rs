//! What the statistics do at set times (`events/crons.ts`): the state of each server every
//! ten minutes, the alerts, the reports, the score of the day, and the old lines erased.
pub mod activity_snapshot;
pub mod alerts;
pub mod old_lines;
pub mod pulse;
pub mod reports;

use runique::prelude::*;

use discord_shared::{server::servers, voices::voice};

/// The servers the bot is in and serves: Discord has described each of them.
fn servers_here() -> HashSet<String> {
    let places = voice::kept(servers::is_served_here);
    places.into_keys().collect()
}

/// A count of the database, in the columns that hold them.
fn as_count(counted: usize) -> i32 {
    i32::try_from(counted).unwrap_or(i32::MAX)
}
