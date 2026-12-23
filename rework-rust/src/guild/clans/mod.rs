//! `/api/dashboard/guilds/{guild_id}/clans`: the clans of a server.
//!
//! Their bets are read here. The clans themselves stay with the bot: their
//! page follows the tasks that spread the members, which only its memory
//! holds, and changing them writes the roles on Discord.
pub mod bets;
