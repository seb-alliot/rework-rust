//! `/api/dashboard/guilds/{guild_id}/tournaments`: the tournaments of a
//! server, the board of one and the results entered.
//!
//! The readings and the drafts are here. Publishing, changing and running one
//! stay with the bot, which posts it on Discord.
mod board;
pub mod drafts;
pub mod formulaires;
pub mod history;
pub mod listing;
mod loading;
mod routes;
pub mod sheet;

pub use routes::routes;
use runique::prelude::*;

const TOURNAMENTS: &str = "tournaments";

#[derive(Deserialize)]
pub struct TournamentInPath {
    tournament_id: String,
}
