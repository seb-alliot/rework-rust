//! The dashboard's Vite server, started with this one in development. In
//! production, this server serves it built (`frontend`).
use reqwest::Url;
use runique::{prelude::is_dev, subprocess::Upstream, tokio::process::Command};

use super::{is_taken, launch, root};
use crate::settings::SETTINGS;

/// Starts Vite on the port of `DASHBOARD_URL`, with `api` as its API. `None`
/// in production, or when it is already running or can't start.
pub async fn start(api: &str) -> Option<Upstream> {
    if !is_dev() {
        return None;
    }
    let url = Url::parse(&SETTINGS.dashboard_url).ok()?;
    if !matches!(url.host_str(), Some("localhost" | "127.0.0.1")) {
        return None;
    }
    let port = url.port_or_known_default()?;
    if is_taken(port).await {
        println!("Dashboard : déjà lancé sur {}", SETTINGS.dashboard_url);
        return None;
    }

    let vite = root().join("node_modules/vite/bin/vite.js");
    if !vite.is_file() {
        eprintln!(
            "Dashboard non lancé : `bun install` à faire dans {}",
            root().display()
        );
        return None;
    }
    // Vite publishes every `DISCORD_*` variable it gets in the pages: the
    // bot's token must never reach it. `spawn` passes none of ours on.
    let mut command = Command::new("node");
    command
        .arg(vite)
        // Another port would break signing in, which comes back to this one.
        .args(["--port", &port.to_string(), "--strictPort"])
        .current_dir(root().join("apps/dashboard"))
        .env("VITE_API_URL", api);
    launch("Dashboard", Upstream::local(port), command)
}
