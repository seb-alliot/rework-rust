//! What starts with the server, or prepares its database.
pub mod bot;
pub mod dashboard;
pub mod seed;

use std::path::Path;

use runique::{
    subprocess::Upstream,
    tokio::{net::TcpStream, process::Command},
};

/// The repository, where the bot and the dashboard are.
pub fn root() -> &'static Path {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    here.parent().unwrap_or(here)
}

async fn is_taken(port: u16) -> bool {
    TcpStream::connect(("localhost", port)).await.is_ok()
}

/// Starts `command`, which answers on `upstream`. `None` when it can't: this
/// server works without it.
///
/// It stops when the `Upstream` is shut down or dropped, and with this server,
/// however it ends.
fn launch(name: &str, upstream: Upstream, command: Command) -> Option<Upstream> {
    upstream
        .spawn(command)
        .inspect_err(|error| eprintln!("{name} non lancé : {error}"))
        .ok()
}
