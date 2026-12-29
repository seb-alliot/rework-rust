//! `/api/dashboard/guilds/{guild_id}/leveling`: the levels members climb by
//! taking part.
//!
//! Here are the settings, the leaderboard, the roles a level gives, the boosts
//! of experience, what a curve changes, the import of another ranking and the
//! seasons, which the bot also opens and closes when their date comes.
pub mod announcement_channel;
pub mod boosts;
pub mod formulaires;
pub mod levels;
pub mod ranked_seasons;
pub mod ranking_import;
mod routes;
pub mod settings;
pub mod settings_changes;

pub use routes::routes;
use runique::utils::aliases::ADb;

use base_web::response::Failure;
use guild_core::{
    access::InGuild,
    features::sections::{self, Sections},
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

/// What a write asks of the rules of its section.
enum Right {
    Configure,
    /// To remove something.
    Delete,
}

/// Refuses a server where `module` is off, and a member who is neither an
/// administrator nor given `right` in its section.
async fn enter_to_change(
    db: &ADb,
    member: &InGuild,
    module: &str,
    right: Right,
) -> Result<(), Failure> {
    let rights = Sections::of(db, member, module).await?.rights(module);
    let may = match right {
        Right::Configure => rights.can_configure,
        Right::Delete => rights.can_delete,
    };
    if member.access.can_manage_settings() || may {
        Ok(())
    } else {
        Err(sections::admins_only())
    }
}
