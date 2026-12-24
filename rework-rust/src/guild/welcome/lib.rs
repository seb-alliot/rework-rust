//! `/api/dashboard/guilds/{guild_id}/announcement` and `…/welcome-thread`:
//! what the bot says to a member who arrives, leaves or boosts, and the
//! thread it opens to walk a newcomer through the server.
//!
//! Only reading is here. Saving these settings checks channels and roles on
//! Discord and posts the menu: the bot keeps it.
pub mod messages;
mod routes;
pub mod thread;

pub use routes::routes;
use runique::utils::aliases::ADb;

use base::common::web::response::Failure;
use guild_core::{
    access::InGuild,
    features::sections::{self, Sections},
};

/// The module, and its section.
const WELCOME: &str = "welcome_goodbye";

/// Refuses a server where the welcome is off, and a member whose role hides
/// the section. These settings name channels and roles: each server of a
/// network keeps its own.
async fn enter(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    let rights = Sections::of(db, member, WELCOME).await?.rights(WELCOME);
    if member.access.can_manage_settings() || rights.can_view {
        Ok(())
    } else {
        Err(sections::closed(WELCOME))
    }
}
