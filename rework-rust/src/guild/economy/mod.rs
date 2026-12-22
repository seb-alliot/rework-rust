//! `/api/dashboard/guilds/{guild_id}/economy`: the game of the server, with
//! its coins, items and adventures.
//!
//! Here are the parts the database alone answers. Writing the game (items,
//! monsters, tower, raids, players) stays with the bot, which checks it with
//! the rules its Discord commands follow.
pub mod adventure_events;
pub mod bestiary_export;
pub mod command_rules;
pub mod gambling;
pub mod inventories;
pub mod items;
pub mod quests;
pub mod recipes;
pub mod rpg_channels;
pub mod settings;
pub mod shop;

use runique::utils::aliases::ADb;

use crate::{
    common::response::Failure,
    guild::{
        access::InGuild,
        features::sections::{self, Sections},
        journal,
    },
};

/// The module, and its section.
const ECONOMY: &str = "economy";
const JOURNAL: &str = "Économie";

/// Refuses a server where the module is off, and a member whose role hides
/// the section: hiding it in the menu isn't enough. Writing is for
/// administrators, which the routes ask for with `InGuild`.
async fn enter(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    let rights = Sections::of(db, member, ECONOMY).await?.rights(ECONOMY);
    if member.access.can_manage_settings() || rights.can_view {
        Ok(())
    } else {
        Err(sections::closed(ECONOMY))
    }
}

async fn note(db: &ADb, member: &InGuild, action: &str, details: &str) {
    let entry = journal::Entry {
        module: JOURNAL,
        action,
        details,
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(db, member, entry).await;
}
