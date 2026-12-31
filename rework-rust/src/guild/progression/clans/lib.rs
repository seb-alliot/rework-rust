//! `/api/dashboard/guilds/{guild_id}/clans`: the clans of a server.
//!
//! Their life on Discord, `/clan` included, is in `discord_clans`, which calls what is here.
pub mod bets;
pub mod changes;
pub mod debts;
pub mod formulaires;
pub mod group_tasks;
pub mod hand_given_points;
pub mod one_clan;
pub mod overview;
pub mod public_page;
pub mod rebalancing;
mod routes;
pub mod seasons;
pub mod settings;
pub mod weekly_digest;

pub use routes::routes;
use runique::prelude::*;

use base_bot::told::live_updates::{self, tell_pages};
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::response::Failure;
use guild_core::{
    access::InGuild,
    features::{
        rights::Rights,
        sections::{self, Sections},
    },
    journal,
    network::data_server,
};

/// The module, and its section.
const CLANS: &str = "clans";
/// The page of the levels reads the clans too, and sets the bonus of the
/// winners.
const LEVELING: &str = "leveling";

/// Refuses a server where the module is off, and who may neither manage the
/// server nor do what `may` asks of the section. Gives the server whose data
/// this one uses.
async fn enter(db: &ADb, member: &InGuild, may: fn(Rights) -> bool) -> Result<String, Failure> {
    let sections = Sections::of(db, member, CLANS).await?;
    if !member.access.can_manage_settings() && !may(sections.rights(CLANS)) {
        return Err(sections::admins_only());
    }
    Ok(data_server(db, &member.guild_id).await)
}

/// What follows a write: the journal, what is kept of the server, the pages
/// open on it.
async fn record_write(engine: &AEngine, member: &InGuild, action: &str, details: &str) {
    let who = member.written_name();
    record_change(engine, &member.guild_id, who, action, details).await;
}

/// [`record_write`] for `who`, as the journal writes them.
async fn record_change(engine: &AEngine, guild_id: &str, who: String, action: &str, details: &str) {
    let entry = journal::Entry {
        module: "Clans",
        action,
        details,
        kind: "Manuel",
        channel_id: None,
    };
    journal::note_from(&engine.db, guild_id, who, entry).await;
    forget_server_at_once(engine, guild_id).await;
    tell_pages(guild_id, live_updates::CLANS);
}
