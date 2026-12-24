//! What the bot refuses on its own: toxic messages, words in nicknames, emojis
//! and stickers, and the tags members display; and what Discord's own AutoMod
//! stopped.
pub mod aegis;
pub mod banned_words;
pub mod discord_triggers;
pub mod emoji_bans;
pub mod filters;
pub mod formulaires;
pub mod nickname_moderation;
mod routes;
pub mod tag_automod;

pub use routes::routes;
use runique::utils::aliases::ADb;

use base::common::web::response::Failure;
use guild_core::{
    access::InGuild,
    features::sections::{self, Sections},
};

/// The module, and its section.
const AUTOMOD: &str = "automod";

/// Refuses a server where AutoMod is off, and a member the section is closed
/// to.
async fn check_read(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    let rights = Sections::of(db, member, AUTOMOD).await?.rights(AUTOMOD);
    if member.access.can_manage_settings() || rights.can_view {
        Ok(())
    } else {
        Err(sections::closed(AUTOMOD))
    }
}
