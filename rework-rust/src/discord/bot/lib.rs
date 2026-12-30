//! The bot on Discord, in a process of its own (`rework-rust bot`): restarting the
//! dashboard doesn't cut it. It only answers what it took over from the TypeScript bot,
//! which is connected beside it.
mod asked;
mod connection;
mod events;
mod interactions;
mod kept_sessions;
mod modules;
mod received;
mod tasks;
mod under_way;

pub use connection::run;
use discord_shared::owner;
use runique::prelude::AEngine;

/// `rework-rust bot-takes /ping suggestions`, or `bot-leaves`: changes which bot answers,
/// at once for what is asked of it, within ten seconds for what it listens to.
pub async fn share(
    engine: &AEngine,
    names: &[String],
    takes: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(unknown) = names.iter().find(|name| !modules::is_known(name)) {
        return Err(format!("{unknown} n'est pas encore en Rust").into());
    }
    let taken = owner::share(engine, names, takes).await?;
    if taken.is_empty() {
        println!("Le bot Rust ne répond à rien : tout reste au bot TypeScript");
    } else {
        println!("Le bot Rust répond à : {}", taken.join(", "));
    }
    Ok(())
}
