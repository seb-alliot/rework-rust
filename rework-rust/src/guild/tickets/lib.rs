//! `/api/dashboard/guilds/{guild_id}/tickets`: the support of the server.
//!
//! Here are the answers the staff keeps ready, the settings, the statistics and
//! the tickets themselves, which live in Discord channels: `cycle` opens, closes
//! and archives them.
pub mod cycle;
pub mod foreign_tickets;
pub mod formulaires;
pub mod handling;
pub mod outside_discord;
pub mod panel;
pub mod quality;
pub mod records;
mod routes;
pub mod setup;

pub use routes::routes;
use runique::aliases::ADb;

use base_web::response::Failure;
use entities_support::ticket;
use guild_core::{
    access::InGuild,
    features::sections::{self, Sections},
    network::data_server_of,
};

/// The module, and its section.
const TICKETS: &str = "tickets";

/// Refuses a server where tickets are off, and a member whose role hides the
/// section: hiding it in the menu isn't enough. Gives the server whose tickets
/// this one uses. Writing is for administrators, which the routes ask for
/// with `InGuild`.
async fn enter(db: &ADb, member: &InGuild) -> Result<String, Failure> {
    let rights = Sections::of(db, member, TICKETS).await?.rights(TICKETS);
    if member.access.can_manage_settings() || rights.can_view {
        Ok(data_server_of(db, &member.guild_id, ticket::Entity).await)
    } else {
        Err(sections::closed(TICKETS))
    }
}

/// The same for a write: administrators, and the roles allowed to set tickets up.
// Bot: dashboard/access.ts, the gate of the writes of a module.
async fn enter_to_write(db: &ADb, member: &InGuild) -> Result<String, Failure> {
    let rights = Sections::of(db, member, TICKETS).await?.rights(TICKETS);
    if member.access.can_manage_settings() || rights.can_view && rights.can_configure {
        Ok(data_server_of(db, &member.guild_id, ticket::Entity).await)
    } else if rights.can_view {
        Err(sections::admins_only())
    } else {
        Err(sections::closed(TICKETS))
    }
}
