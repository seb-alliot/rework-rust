//! The drops themselves: one falls in a channel at its time, the members pick it up with
//! its button, are paid, and its message ends with who got it.
// Bot: dropService.ts, and packages/shared/src/drops/policy.ts for its rules.
mod activity;
mod chance;
mod claiming;
mod closing;
mod cycle;
mod items;
mod look;
mod modes;
mod payment;
mod places;
mod planning;
mod publishing;
mod removing;
mod rules;
mod settling;

pub use claiming::{Claimed, Claimer, claim};
pub use closing::close_full;
pub use cycle::run_cycle;

use runique::prelude::*;

use base_discord::{DiscordError, server_content::channels};
use entities_games::drop;
use guild_core::features;

/// The drops read at once, and those of them handled: the rest has its turn a minute
/// later. More are read, as another bot may serve some.
const READ_AT_ONCE: u64 = 500;
const HANDLED_AT_ONCE: usize = 50;

/// The module that holds what a kind of drop gives: once off, nothing would be paid.
fn module_of(kind: &str) -> Option<&'static str> {
    match kind {
        "XP" => Some("leveling"),
        "CLAN_POINTS" => Some("clans"),
        "RPG_XP" | "COINS" | "RPG_ITEM" => Some("economy"),
        _ => None,
    }
}

/// The modules that run on the server: opened, in its plan, with those they need.
async fn running_modules(db: &ADb, guild_id: &str) -> Result<HashSet<&'static str>, DbErr> {
    let server = features::of_server_named(db, guild_id).await?;
    let states = server.map(|(.., states)| states).unwrap_or_default();
    let on = states.into_iter().filter(|(_, is_on)| *is_on);
    Ok(on.map(|(module, _)| module).collect())
}

/// Whether the server still gives what this kind of drop holds.
async fn is_given(db: &ADb, guild_id: &str, kind: &str) -> Result<bool, DbErr> {
    let Some(module) = module_of(kind) else {
        return Ok(false);
    };
    Ok(running_modules(db, guild_id).await?.contains(module))
}

/// The server a drop fell on. Its row names another one in a network: the one whose data
/// they share.
async fn server_of(drop: &drop::Model) -> Result<String, DiscordError> {
    let channel = channels::read(&drop.channel_id).await?;
    let server = channel.and_then(|channel| channel.guild_id);
    Ok(server.unwrap_or_else(|| drop.guild_id.clone()))
}

/// What gathers the winners of a drop in one message of the channel that follows the clan
/// points.
fn feed_group(drop_id: &str) -> String {
    format!("drop:{drop_id}")
}
