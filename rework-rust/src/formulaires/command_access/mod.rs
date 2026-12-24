//! Who may use the bot's commands: `/dashboard/{guild_id}/command-access`.
//! Written by hand: the rules of every command share one JSON column, which
//! `guild::economy::command_rules` reads and writes.
mod command_rule;
mod command_switches;

pub use command_rule::CommandRule;
pub use command_switches::CommandSwitches;
