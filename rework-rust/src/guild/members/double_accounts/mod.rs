//! `/api/dashboard/guilds/{guild_id}/linked-accounts`, `/members/{user_id}/link`
//! and what the page `/security/accounts` writes: the accounts suspected or
//! confirmed to be one member's.
//!
//! Listing the detections and scanning the members stay with the bot: both
//! read the members Discord gives it.
mod decisions;
mod detections;
mod groups;
mod link_changes;
mod links;
mod pairing;
pub mod settings;

use runique::{prelude::*, translation::t, utils::aliases::ADb};

pub use self::{
    detections::{check_detection_decision, dismiss, link as link_detected, restore},
    groups::{Group, GroupAccount, groups},
    link_changes::{check_link_decision, check_link_removal, decide, remove},
    links::read,
    pairing::{link_member, unlink_member},
};
use base_web::response::Failure;
use guild_core::{
    access::{Doing, InGuild},
    features::sections::{self, Sections},
};

/// The module the links and the detections belong to, and its section.
const DOUBLE_ACCOUNTS: &str = "double_accounts";

#[derive(Deserialize)]
pub struct MemberInPath {
    user_id: String,
}

/// Refuses a server where the module is off, and a member the section doesn't
/// let do it.
async fn enter(db: &ADb, member: &InGuild, doing: Doing) -> Result<(), Failure> {
    let rights = Sections::of(db, member, DOUBLE_ACCOUNTS)
        .await?
        .rights(DOUBLE_ACCOUNTS);
    if member.access.can_manage_settings() {
        return Ok(());
    }
    let (is_allowed, refusal) = match doing {
        Doing::Reading => (rights.can_view, sections::closed(DOUBLE_ACCOUNTS)),
        Doing::Writing => (rights.can_configure, sections::admins_only()),
        Doing::Removing => (rights.can_delete, sections::admins_only()),
    };
    if is_allowed { Ok(()) } else { Err(refusal) }
}

fn refused(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &t(why))
}
