//! `/api/dashboard/guilds/{guild_id}/tag-automod`: what the bot does about the
//! server tags members display. A server blocks or allows tags by rule, and
//! lets the bot answer waves of arrivals wearing the same one.
//!
//! What happens as members arrive or change their tag stays with the bot, which hears it
//! from Discord.
pub mod events;
pub mod fleet;
pub mod overview;
pub mod rules;
pub mod server_scan;
pub mod servers;
pub mod settings;
mod shown_settings;

use runique::utils::aliases::ADb;

use base_bot::told::after_write::{self, tell_bot};
use base_web::response::Failure;
use guild_core::{
    access::{Doing, InGuild},
    features::sections::{self, Sections},
    journal,
};

/// The section whose rights open the page. No module gates it.
const RAID_PROTECTION: &str = "raid_protection";

const JOURNAL: &str = "Automod des tags";

/// Refuses a member the section doesn't let do this. An administrator does
/// everything.
async fn enter(db: &ADb, member: &InGuild, doing: Doing) -> Result<(), Failure> {
    let rights = Sections::of_any_module(db, member)
        .await?
        .rights(RAID_PROTECTION);
    if member.access.can_manage_settings() {
        return Ok(());
    }
    match doing {
        Doing::Reading if rights.can_view => Ok(()),
        Doing::Reading => Err(sections::closed(RAID_PROTECTION)),
        Doing::Writing if rights.can_configure => Ok(()),
        Doing::Removing if rights.can_delete => Ok(()),
        Doing::Writing | Doing::Removing => Err(sections::admins_only()),
    }
}

/// Refuses who may not write the settings nor the rules.
pub async fn check_write(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    enter(db, member, Doing::Writing).await
}

/// Refuses who may not remove a rule.
pub async fn check_removal(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    enter(db, member, Doing::Removing).await
}

/// The bot keeps the settings and the rules in memory, and tells the pages
/// open.
fn tell_changed(guild_id: &str) {
    tell_bot(guild_id, after_write::TAG_AUTOMOD);
}

async fn note(db: &ADb, member: &InGuild, action: &str, details: &str) {
    journal::note_by_hand(db, member, JOURNAL, action, details).await;
}
