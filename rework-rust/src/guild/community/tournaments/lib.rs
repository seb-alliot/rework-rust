//! `/api/dashboard/guilds/{guild_id}/tournaments`: the tournaments of a
//! server, the board of one and the results entered.
//!
//! The bot answers the members on Discord, draws the board on the message of one under
//! way, and runs its votes and its live draw.
mod bets;
mod board;
pub mod changes;
pub mod drafts;
pub mod entrants;
pub mod formulaires;
mod held;
pub mod history;
pub mod listing;
mod loading;
mod on_discord;
pub mod own_record;
pub mod public_page;
pub mod results;
mod routes;
pub mod running;
pub mod sheet;
mod waiting_list;
mod whole;

pub use routes::routes;
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use base_database::whole_row::whole_row;
use base_web::response::Failure;
use board::phases;
use entities_community_life::tournament;

const TOURNAMENTS: &str = "tournaments";

#[derive(Deserialize)]
pub struct TournamentInPath {
    tournament_id: String,
}

/// A refusal named `code`, with its text of `locales/{lang}/api.json`.
fn refused(status: StatusCode, code: &str) -> Failure {
    let why = json!({ "error": t(&format!("api.{code}")), "code": code });
    Failure::Refused(status, why)
}

/// A tournament as it is shown, its phases with their usual values.
fn shown_tournament(tournament: &tournament::Model) -> Value {
    let mut shown = whole_row(tournament);
    shown["phases"] = json!(phases::read(&tournament.phases));
    shown
}
