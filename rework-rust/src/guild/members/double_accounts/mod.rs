//! `/api/dashboard/guilds/{guild_id}/linked-accounts`, `/linked-groups`, `/detections`,
//! `/members/{user_id}/link` and what the page `/security/accounts` writes: the accounts
//! suspected or confirmed to be one member's.
pub(crate) mod decisions;
mod detections;
pub mod evidence;
mod groups;
mod link_changes;
mod links;
pub(crate) mod pairing;
pub mod sent_decisions;
pub mod settings;
pub(crate) mod suspected_links;
pub mod young_accounts;

use runique::prelude::*;

pub use self::{
    detections::{
        Decided, check_detection_decision, clear, confirm, dismiss, link as link_detected, restore,
    },
    groups::{Group, GroupAccount, groups},
    link_changes::{check_link_decision, check_link_removal, decide, remove},
    links::read,
    pairing::{
        Linking, Pair, ask_for_link, link_by_hand, link_member, refuse_link, said_by_hand,
        unlink_by_hand, unlink_member,
    },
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
    pub user_id: String,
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
