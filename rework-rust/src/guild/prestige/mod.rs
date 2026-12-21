//! `/api/dashboard/guilds/{guild_id}/ranked`: the prestige ranking of a
//! server.
//!
//! Only its events are answered here. The ladder, the ranking and the roles of
//! each tier stay with the bot, which computes them with the rules it shares
//! with its Discord commands.
pub mod events;

/// The module the ranking belongs to. No section narrows it: its writes are
/// for administrators.
const PRESTIGE: &str = "prestige";
