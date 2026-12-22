//! `/api/dashboard/guilds/{guild_id}/drops`: the rewards the bot drops in a
//! channel for the first members who pick them up.
//!
//! Only the past drops are read here. The settings go through the rules the
//! bot's own draw follows, and the winners' names come from Discord: the bot
//! keeps them.
pub mod history;
