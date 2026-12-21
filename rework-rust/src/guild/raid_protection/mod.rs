//! `/api/dashboard/guilds/{guild_id}/raid-protection`: what members report,
//! the invitations waiting for the staff, and the messages the anti-spam
//! weighed.
//!
//! The settings and everything that locks the server stay with the bot: it
//! keeps them in memory and applies them on Discord.
pub mod invite_requests;
pub mod reports;
pub mod spam_samples;

use runique::utils::aliases::ADb;

use crate::{
    common::response::Failure,
    guild::{
        access::InGuild,
        features::sections::{self, Sections},
    },
};

/// The module the pages belong to, and its section.
const RAID_PROTECTION: &str = "raid_protection";

/// The most rows a list shows.
const MOST_LISTED: u64 = 100;

#[derive(Clone, Copy)]
enum Doing {
    Reading,
    Writing,
}

/// Refuses a server where the module is off, and a member the section doesn't
/// let do this. An administrator does everything.
async fn enter(db: &ADb, member: &InGuild, doing: Doing) -> Result<(), Failure> {
    let rights = Sections::of(db, member, RAID_PROTECTION)
        .await?
        .rights(RAID_PROTECTION);
    if member.access.can_manage_settings() {
        return Ok(());
    }
    match doing {
        Doing::Reading if rights.can_view => Ok(()),
        Doing::Reading => Err(sections::closed(RAID_PROTECTION)),
        Doing::Writing if rights.can_configure => Ok(()),
        Doing::Writing => Err(sections::admins_only()),
    }
}
