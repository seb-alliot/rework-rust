//! `/api/dashboard/guilds/{guild_id}/archipelago`: the sea the members of a server
//! explore together, its settings and their doubloons.
//!
//! Only the seed of a sea is stored: its map is computed again, as the bot does
//! (`services/features/archipelago`), draw for draw. The bot keeps the game itself, and
//! what it paints: the ground of the map and the souvenir of a sea that ends.
mod boats;
pub mod chart;
mod explored;
mod hexagons;
pub mod overview;
mod prowlers;
pub mod purses;
mod rules;
mod sea;
mod seeded;
pub mod settings;

use runique::{prelude::StatusCode, translation::t, utils::aliases::ADb};

use base_web::response::Failure;
use guild_core::{
    access::InGuild,
    features::{rights::Rights, sections::Sections},
    journal,
};

/// The module, and its section.
const MODULE: &str = "archipelago";
const JOURNAL: &str = "L'Archipel";

/// Refuses who can't see the section, and tells what the others may do there.
async fn enter(db: &ADb, member: &InGuild) -> Result<Rights, Failure> {
    Ok(Sections::to_see(db, member, MODULE).await?.rights(MODULE))
}

/// The same for what changes the game or shows more of it than the players see: for who
/// manages the server or configures the section.
async fn enter_to_manage(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    let rights = enter(db, member).await?;
    if member.access.can_manage_settings() || rights.can_configure {
        Ok(())
    } else {
        let status = StatusCode::FORBIDDEN;
        Err(refused(
            status,
            "api.archipelago_forbidden",
            "arc_forbidden",
        ))
    }
}

/// A refusal the scripts and the pages know as `code`.
fn refused(status: StatusCode, why: &str, code: &str) -> Failure {
    Failure::refused_with(status, &t(why), Some(code))
}

async fn note(db: &ADb, member: &InGuild, action: &str, details: &str) {
    journal::note_by_hand(db, member, JOURNAL, action, details).await;
}
