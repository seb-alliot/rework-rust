//! Who the rules touch today, and the servers one can aim at. The bot goes through
//! the members Discord gives it: it alone tells.
mod members;
mod servers;

use runique::prelude::*;

use members::Match;

pub use members::{apply_to_server, preview_rule, scan_server};
pub use servers::search_servers;

/// `POST /tag-automod/scan`.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Answer {
    scanned: u64,
    with_tag: u64,
    total: usize,
    matches: Vec<Match>,
}
