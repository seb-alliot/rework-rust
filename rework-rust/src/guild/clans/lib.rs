//! `/api/dashboard/guilds/{guild_id}/clans`: the clans of a server.
//!
//! The clans, their settings, their bets and the debts are handled here. The
//! bot keeps the page itself, which follows the tasks that spread the members
//! and that only its memory holds, and whatever moves roles or points: it writes
//! on Discord.
pub mod bets;
pub mod changes;
pub mod debts;
pub mod formulaires;
mod routes;
pub mod settings;

pub use routes::routes;
use runique::{prelude::*, utils::aliases::ADb};

use base::{
    bot::told::live_updates::{self, tell_pages},
    cache::shared_with_bot::forget_server_at_once,
    common::web::response::Failure,
};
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
    let entry = journal::Entry {
        module: "Clans",
        action,
        details,
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(&engine.db, member, entry).await;
    forget_server_at_once(engine, &member.guild_id).await;
    tell_pages(&member.guild_id, live_updates::CLANS);
}
