//! Where the repository is on this machine.
use std::path::Path;

/// The repository, where the bot and the dashboard are, over `rework-rust/src/base`.
pub fn root() -> &'static Path {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    here.ancestors().nth(3).unwrap_or(here)
}
