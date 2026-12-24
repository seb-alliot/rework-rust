//! `/api/dashboard/guilds/{guild_id}/ranked`: the prestige ranking of a
//! server.
//!
//! Its settings, its events, its ranking, and what a ladder or the loss of
//! points for inactivity would change, are answered here, as is the role each
//! tier gives. Making these roles and giving them stay with the bot, which writes
//! on Discord; so does the page as a whole, which shows how far that writing went.
pub mod change_settings;
pub mod events;
pub mod global_ranking;
pub mod inactivity_decay;
mod ladder;
pub mod ladder_impact;
pub mod leaderboard;
pub mod member_sheet;
pub mod tier_roles;

use runique::utils::aliases::ADb;

use crate::{
    common::response::Failure,
    guild::{
        access::InGuild,
        features::sections::{self, Sections},
    },
};

/// The module of the ranking, and the section of the management center that
/// opens it.
const PRESTIGE: &str = "prestige";

/// What the member is about to do.
#[derive(Clone, Copy)]
enum Doing {
    Reading,
    Writing,
    Removing,
}

/// Lets in the administrators, and the roles the management center gave the
/// section to.
async fn enter(db: &ADb, member: &InGuild, doing: Doing) -> Result<(), Failure> {
    let rights = Sections::of(db, member, PRESTIGE).await?.rights(PRESTIGE);
    if member.access.can_manage_settings() {
        return Ok(());
    }
    match doing {
        Doing::Reading if !rights.can_view => Err(sections::closed(PRESTIGE)),
        Doing::Writing if !rights.can_configure => Err(sections::admins_only()),
        Doing::Removing if !rights.can_delete => Err(sections::admins_only()),
        _ => Ok(()),
    }
}
