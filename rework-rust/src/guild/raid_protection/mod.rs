//! `/api/dashboard/guilds/{guild_id}/raid-protection`: how the server
//! defends itself, what members report, the invitations waiting for the
//! staff, and the messages the anti-spam weighed.
//!
//! Changing the settings and everything that locks the server stay with the
//! bot: it applies them on Discord.
pub mod file_rules;
pub mod invite_lineage;
pub mod invite_requests;
pub mod jail;
pub mod reports;
pub mod security_audit;
pub mod settings;
pub mod spam_samples;
pub mod spam_settings;
pub mod vision;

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
    Removing,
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
        Doing::Removing if rights.can_delete => Ok(()),
        Doing::Writing | Doing::Removing => Err(sections::admins_only()),
    }
}
