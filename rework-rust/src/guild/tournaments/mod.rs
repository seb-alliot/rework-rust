//! `/api/dashboard/guilds/{guild_id}/tournaments`: the tournaments of a
//! server, the board of one and the results entered.
//!
//! Only the readings are here. Creating, publishing and running one stay with
//! the bot, which posts it on Discord.
mod board;
pub mod history;
pub mod listing;
mod loading;
pub mod sheet;

use runique::prelude::*;

const TOURNAMENTS: &str = "tournaments";

#[derive(Deserialize)]
pub struct TournamentInPath {
    tournament_id: String,
}
