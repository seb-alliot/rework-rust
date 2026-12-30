//! `/api/dashboard/guilds/{guild_id}/events/{event_id}/tournament`: the board
//! of a tournament, its seeds and its scores, as the bot's
//! `tournament/tournamentService.ts`. Registering is done on Discord, with the
//! bot.
mod bracket;
mod computed_board;
pub(crate) mod podium;
pub mod public_page;
mod scores;
pub mod seeding;
mod seeds_and_scores;

use runique::{
    prelude::{serde_json::json, *},
    translation::Lang,
};

use super::EventInPath;
use base_bot::told::live_updates::{self, tell_pages};
use base_redis::server_language;
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::response::Failure;
use computed_board::{own_tournament, shown_board, tournament_board};
use guild_core::access::InGuild;

pub use seeds_and_scores::{clear, generate, report, reset, swap};

fn refused(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, why)
}

/// The language the bot speaks on the server: its own choice, else English.
async fn language(engine: &AEngine, guild_id: &str) -> Lang {
    let chosen = server_language::chosen(engine, guild_id).await;
    let french = chosen.as_deref() == Some("fr");
    Lang::from(if french { "fr" } else { "en" })
}

/// What every change answers: the bot reads the server again, the pages open
/// on it are told, then the board as it is now.
async fn changed(engine: &AEngine, member: &InGuild, event_id: &str) -> Result<Response, Failure> {
    forget_server_at_once(engine, &member.guild_id).await;
    tell_pages(&member.guild_id, live_updates::EVENTS);
    let tournament = tournament_board(engine, event_id).await?;
    Ok(Json(json!({ "tournament": tournament })).into_response())
}

/// `GET …/tournament`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(EventInPath { event_id }): Path<EventInPath>,
) -> Result<Response, Failure> {
    let loaded = own_tournament(&engine.db, &member, &event_id).await?;
    let tournament = shown_board(&engine, loaded).await?;
    Ok(Json(json!({ "tournament": tournament })).into_response())
}
