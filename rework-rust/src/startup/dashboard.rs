//! The dashboard in development, started with this server. When `DASHBOARD_URL`
//! is this server, it serves the build as in production (`frontend`) and Vite
//! rebuilds it at each change; otherwise Vite serves it on its own port. In
//! production, this server serves it built.
use reqwest::Url;
use runique::{prelude::is_dev, subprocess::Upstream, tokio::process::Command};

use super::{is_taken, launch};
use base::common::repository::root;
use base::settings::SETTINGS;

/// Starts Vite for this server on `port`: rebuilding the dashboard when
/// `DASHBOARD_URL` is this server, else serving it on its own port. `None` in
/// production, or when it is already running or can't start.
pub async fn start(port: u16) -> Option<Upstream> {
    if !is_dev() {
        return None;
    }
    let url = Url::parse(&SETTINGS.dashboard_url).ok()?;
    if !matches!(url.host_str(), Some("localhost" | "127.0.0.1")) {
        return None;
    }
    let vite_port = url.port_or_known_default()?;
    let served_here = vite_port == port;
    if !served_here && is_taken(vite_port).await {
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
    let api_url = if served_here {
        String::new()
    } else {
        format!("http://localhost:{port}")
    };
    // Vite publishes every `DISCORD_*` variable it gets in the pages: the
    // bot's token must never reach it. `spawn` passes none of ours on.
    let mut command = Command::new("node");
    command.arg(vite);
    if served_here {
        // The page reloads itself after each build (`reloadOnBuild` in
        // vite.config.ts).
        command.args(["build", "--watch"]);
    } else {
        // Another port would break signing in, which comes back to this one.
        command.args(["--port", &vite_port.to_string(), "--strictPort"]);
    }
    command
        .current_dir(root().join("apps/dashboard"))
        // Served here, the dashboard calls its API on its own origin, whatever
        // the host it is opened on.
        .env("VITE_API_URL", api_url);
    launch("Dashboard", Upstream::local(vite_port), command)
}
