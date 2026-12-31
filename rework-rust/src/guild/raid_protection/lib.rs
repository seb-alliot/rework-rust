//! `/api/dashboard/guilds/{guild_id}/raid-protection`: how the server
//! defends itself, what members report, the invitations waiting for the
//! staff, and the messages the anti-spam weighed.
pub mod arrivals;
pub mod content;
pub mod emergency;
pub mod incidents;
pub mod invites;
pub mod jail;
mod public_journal;
pub mod recap;
pub mod reports;
pub mod role_hierarchy;
mod routes;
pub mod security_audit;
mod sent_values;
pub mod settings;
pub mod shield;
pub mod spam;
pub mod transparency;
pub mod transparency_channel;

pub use routes::routes;
use std::collections::BTreeMap;

use runique::prelude::*;

use base_web::response::Failure;
use guild_core::{
    access::{Doing, InGuild},
    features::sections::{self, Sections},
};

/// The module the pages belong to, and its section.
pub const RAID_PROTECTION: &str = "raid_protection";

/// The most rows a list shows.
const MOST_LISTED: u64 = 100;

/// `{ name: value }`, for the routes that answer with a single thing.
fn answer_of(name: &str, value: impl Serialize) -> Response {
    Json(BTreeMap::from([(name, value)])).into_response()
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
