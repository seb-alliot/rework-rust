//! The TypeScript bot, started with this server in development: it answers the
//! routes not rewritten in Rust yet. In production, it runs on its own.
use std::{
    env,
    ffi::OsString,
    path::{Path, PathBuf},
    time::Duration,
};

use reqwest::Url;
use runique::{prelude::is_dev, subprocess::Upstream, tokio::process::Command};

use super::{is_taken, launch};
use base_bot::relay::BOT_API_PORT;
use base_settings::repository::root;
use base_settings::text;

/// The bot gives its shards 8 seconds to write what they hold.
const STOP_TIME: Duration = Duration::from_secs(10);

/// What must be there before the first start, with the command making it.
const PREPARED: [(&str, &str); 2] = [
    ("node_modules/.prisma/client", "bun db:generate"),
    (
        "apps/bot/src/lib/paraglide",
        "bun run --filter @kotbo/bot build:i18n",
    ),
];

/// Starts the bot on its own database, `BOT_DATABASE_URL`. `None` in
/// production, or when it is already running or can't start.
pub async fn start() -> Option<Upstream> {
    if !is_dev() {
        return None;
    }
    if is_taken(BOT_API_PORT).await {
        println!("Bot : déjà lancé sur le port {BOT_API_PORT}");
        return None;
    }
    let database = database()
        .inspect_err(|reason| eprintln!("Bot non lancé : {reason}"))
        .ok()?;
    for (path, command) in PREPARED {
        if !root().join(path).exists() {
            let root = root().display();
            eprintln!("Bot non lancé : `{command}` à faire dans {root}");
            return None;
        }
    }

    let mut command = Command::new(bun());
    command
        .args(["run", "src/launcher.ts"])
        .current_dir(root().join("apps/bot"))
        .envs(env::vars_os().filter(|(name, _)| !is_ours(name)))
        .env("DATABASE_URL", database)
        .env("DASHBOARD_API_PORT", BOT_API_PORT.to_string());
    let upstream = Upstream::local(BOT_API_PORT).shutdown_grace(STOP_TIME);
    launch("Bot", upstream, command)
}

/// The bot's database. It can't be this server's: their tables have the same
/// names, not the same columns.
fn database() -> Result<String, &'static str> {
    let bot = text("BOT_DATABASE_URL").ok_or("BOT_DATABASE_URL absent du .env")?;
    let place = |url: &str| {
        Url::parse(url)
            .ok()
            .map(|url| (url.port().unwrap_or(5432), url.path().to_string()))
    };
    let ours = text("DATABASE_URL").and_then(|url| place(&url));
    match place(&bot) {
        None => Err("BOT_DATABASE_URL n'est pas une adresse valide"),
        theirs if theirs == ours => {
            Err("BOT_DATABASE_URL doit désigner une autre base que DATABASE_URL")
        }
        Some(_) => Ok(bot),
    }
}

/// This server's own variables, which the bot has no use for.
fn is_ours(name: &OsString) -> bool {
    name.to_str().is_none_or(|name| {
        name.starts_with("DB_")
            || matches!(
                name,
                "SECRET_KEY" | "IP_SERVER" | "PORT" | "BOT_DATABASE_URL"
            )
    })
}

/// Bun where its installer puts it, as a terminal opened before doesn't know
/// it; else the one of the `PATH`.
fn bun() -> PathBuf {
    env::var_os("HOME")
        .map(|home| Path::new(&home).join(".bun/bin/bun"))
        .filter(|bun| bun.is_file())
        .unwrap_or_else(|| PathBuf::from("bun"))
}
