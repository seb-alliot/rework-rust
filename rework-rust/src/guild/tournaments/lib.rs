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
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use base_database::whole_row::whole_row;
use board::phases;
use entities_community_life::tournament;

const TOURNAMENTS: &str = "tournaments";

#[derive(Deserialize)]
pub struct TournamentInPath {
    tournament_id: String,
}

/// A tournament as it is shown, its phases with their usual values.
fn shown_tournament(tournament: &tournament::Model) -> Value {
    let mut shown = whole_row(tournament);
    shown["phases"] = json!(phases::read(&tournament.phases));
    shown
}
