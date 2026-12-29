//! Who the rules touch today, and the servers one can aim at.
mod members;
mod servers;

pub use members::{apply_to_server, preview_rule, scan_server};
pub use servers::search_servers;
