//! `/api/dashboard/guilds/{guild_id}/leveling`: the levels members climb by
//! taking part.
//!
//! Here are the settings, the leaderboard, the roles a level gives, what a
//! curve would change and how the seasons stand. Saving the curve, the imports
//! and running a season stay with the bot.
mod curve;
pub mod curve_impact;
pub mod leaderboard;
pub mod role_rewards;
pub mod season_reading;
mod season_rewards;
mod season_standings;
pub mod seasons;
pub mod settings;

use runique::utils::aliases::ADb;

use crate::{
    common::response::Failure,
    guild::{
        access::InGuild,
        features::sections::{self, Sections},
    },
};

/// The module of the levels, and its section.
const LEVELING: &str = "leveling";

/// Lets in who may read the page of `module`, whose section has the same name:
/// the administrators, and the roles the management center gave it to.
async fn enter_to_read(db: &ADb, member: &InGuild, module: &str) -> Result<Sections, Failure> {
    let sections = Sections::of(db, member, module).await?;
    if member.access.can_manage_settings() || sections.rights(module).can_view {
        Ok(sections)
    } else {
        Err(sections::closed(module))
    }
}
