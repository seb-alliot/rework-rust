//! What Kotbo takes over from the other bots of a server:
//! `/dashboard/{guild_id}/migration`.
mod found_ids;
mod ticked_proposals;

pub use found_ids::{Assignments, BotExport, FoundId, SETTINGS, each_once, fill_settings};
pub use ticked_proposals::TickedProposals;
