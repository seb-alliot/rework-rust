//! `/api/dashboard/guilds/{guild_id}/drops`: the rewards the bot drops in a
//! channel for the first members who pick them up.
//!
//! The settings, the past drops and their winners are read and written here.
//! Turning the module on or off goes through the bot, with those it needs.
//!
//! What happens in the channels themselves is in [`falling`].
pub mod falling;
pub mod formulaires;
pub mod history;
mod routes;
pub mod settings;
pub mod settings_changes;
pub mod winners;

pub use routes::routes;
