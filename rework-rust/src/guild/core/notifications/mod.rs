//! `/api/dashboard/guilds/{guild_id}/notifications`: where each section of
//! the dashboard announces what happens in it.
//!
//! Changing a section's line stays with the bot: it checks the channel and
//! the roles on Discord.
pub mod feature_settings;
pub mod unread;
