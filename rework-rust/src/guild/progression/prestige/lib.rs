//! `/api/dashboard/guilds/{guild_id}/ranked`: the prestige ranking of a
//! server.
//!
//! Its settings, its events, its ranking, the role each tier gives, and what a
//! ladder or the loss of points for inactivity would change. The bot counts the
//! points the members earn, and runs the daily pass that takes some.
pub mod announcement_channel;
pub mod change_settings;
pub mod earned_points;
pub mod event_announcements;
pub mod events;
pub mod formulaires;
pub mod global_ranking;
pub mod inactivity_decay;
pub mod ladder;
pub mod ladder_impact;
pub mod leaderboard;
pub mod member_points;
pub mod member_sheet;
pub mod overview;
pub mod public_ranking;
mod routes;
mod running_event;
pub mod season_closing;
mod streak;
mod tier_announcement;
pub mod tier_roles;
pub mod upkeep;

pub use routes::routes;
use runique::aliases::ADb;

use base_web::response::Failure;
use guild_core::{
    access::{Doing, InGuild},
    features::sections::{self, Sections},
};

/// The module of the ranking, and the section of the management center that
/// opens it.
const PRESTIGE: &str = "prestige";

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
