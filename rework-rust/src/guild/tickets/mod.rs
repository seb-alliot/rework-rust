//! `/api/dashboard/guilds/{guild_id}/tickets`: the support of the server.
//!
//! Here are the answers the staff keeps ready, the settings, the statistics
//! and what is removed from the database alone. Tickets themselves live in Discord channels: opening, answering and closing them
//! stay with the bot.
pub mod agents;
pub mod blacklist;
pub mod change_settings;
pub mod channel_name;
pub mod deletion_lock;
pub mod inbox;
mod journal;
mod live_conversation;
pub mod macros;
mod old_transcript_page;
mod one_ticket;
pub mod out_of_archives;
pub mod outside_discord;
pub mod priority_and_tags;
pub mod satisfaction;
pub mod settings;
pub mod signature;
pub mod signed_transcript;
pub mod statistics;
pub mod ticket_sheet;
mod ticket_types;
pub mod transcript_reading;
pub mod transcripts;

use runique::utils::aliases::ADb;

use crate::{
    common::response::Failure,
    guild::{
        access::InGuild,
        features::sections::{self, Sections},
        network::data_server,
    },
};

/// The module, and its section.
const TICKETS: &str = "tickets";

/// Refuses a server where tickets are off, and a member whose role hides the
/// section: hiding it in the menu isn't enough. Gives the server whose data
/// this one uses. Writing is for administrators, which the routes ask for
/// with `InGuild`.
async fn enter(db: &ADb, member: &InGuild) -> Result<String, Failure> {
    let rights = Sections::of(db, member, TICKETS).await?.rights(TICKETS);
    if member.access.can_manage_settings() || rights.can_view {
        Ok(data_server(db, &member.guild_id).await)
    } else {
        Err(sections::closed(TICKETS))
    }
}
