//! The results of the matches, their time and their place, and what each one brings: the
//! tournament over or under way again, its champion told, the bets given back.
mod entering;
mod schedule;
mod sent_scores;
mod undoing;

pub use entering::{clear, enter as enter_result};
pub use schedule::set as set_schedule;
pub use undoing::undo;

use runique::prelude::{serde_json::Value, *};

use super::{
    bets,
    board::{Board, are_places},
    held::{self, is_started},
    loading::{self, Entered, FINISHED, RUNNING},
    on_discord::{planned_event, public_page, tell_bot, tell_change},
    refused,
    whole::{Team, whole},
};
use base_bot::told::business_events::{BusinessEvent, announce};
use base_database::db::now;
use base_web::response::Failure;
use base_writing::sent_values::number;
use entities_community_life::tournament::{ActiveModel, Column, Entity, Model};
use runique::sea_orm::Condition;

/// The match an address names.
#[derive(Deserialize)]
pub struct MatchInPath {
    tournament_id: String,
    phase: String,
    stage: String,
    round: String,
    position: String,
}

/// Its place on the board.
struct Spot<'a> {
    phase: i32,
    stage: &'a str,
    round: i32,
    position: i32,
}

impl MatchInPath {
    fn spot(&self) -> Result<Spot<'_>, Failure> {
        let whole = |text: &str| {
            let sent = number(Some(&Value::String(text.to_string())))?;
            let is_place = sent.fract() == 0.0 && (0.0..=f64::from(i32::MAX)).contains(&sent);
            is_place.then_some(sent as i32)
        };
        let is_stage = (1..=4).contains(&self.stage.len())
            && self
                .stage
                .bytes()
                .all(|sign| sign.is_ascii_uppercase() || sign.is_ascii_digit());
        let numbers = (
            whole(&self.phase),
            whole(&self.round),
            whole(&self.position),
        );
        match numbers {
            (Some(phase), Some(round), Some(position)) if is_stage => Ok(Spot {
                phase,
                stage: &self.stage,
                round,
                position,
            }),
            _ => Err(no_match()),
        }
    }
}

fn no_match() -> Failure {
    refused(StatusCode::NOT_FOUND, "tournament_match_not_found")
}

fn not_running() -> Failure {
    refused(StatusCode::CONFLICT, "tournament_not_running")
}

/// The member to name for a place: who holds it, or the captain of the team.
fn contact(
    entrants: &[Entered],
    teams: &HashMap<String, Team>,
    entrant_id: &str,
) -> Option<String> {
    let entrant = entrants.iter().find(|entrant| entrant.id == entrant_id)?;
    let captain = || Some(teams.get(entrant_id)?.players.first()?.user_id.clone());
    entrant.user_id.clone().or_else(captain)
}

/// Brings the tournament to its board after a result or a forfeit: over or under way
/// again, its champion told, the bets on what won't be played given back.
pub(super) async fn settle(
    engine: &AEngine,
    guild_id: &str,
    data_id: &str,
    tournament_id: &str,
) -> Result<Board, Failure> {
    let db = &engine.db;
    // Read after the write: the board says whether the tournament is over.
    let tournament = held::read(db, data_id, tournament_id).await?;
    let whole = whole(db, guild_id, &tournament).await?;
    let board = &whole.loaded.board;
    if is_started(&tournament) {
        let status = if board.complete { FINISHED } else { RUNNING };
        if status != tournament.status {
            Entity::update_many()
                .set(ActiveModel {
                    status: Set(status.to_string()),
                    finished_at: Set(board.complete.then(now)),
                    updated_at: Set(now()),
                    ..Default::default()
                })
                .filter(Column::Id.eq(tournament_id))
                .filter(Column::Status.eq(&tournament.status))
                .exec(db)
                .await?;
            planned_event::follow_aside(engine, guild_id, tournament_id);
        }
        if board.complete {
            let entrants = &whole.loaded.entrants;
            tell_champion(engine, guild_id, &tournament, board, entrants, &whole.teams).await?;
        }
    }
    bets::refund_forfeits(db, guild_id, tournament_id, board).await;
    tell_change(engine, guild_id).await;
    tell_bot(guild_id, tournament_id);
    Ok(whole.loaded.board)
}

/// Tells who won, once: two results at the same time name one champion, and a correction
/// that keeps the same one tells nothing.
async fn tell_champion(
    engine: &AEngine,
    guild_id: &str,
    tournament: &Model,
    board: &Board,
    entrants: &[Entered],
    teams: &HashMap<String, Team>,
) -> Result<(), DbErr> {
    let Some(champion) = &board.champion else {
        return Ok(());
    };
    let id = champion.id.as_str();
    let is_another = Condition::any()
        .add(Column::AnnouncedChampionId.is_null())
        .add(Column::AnnouncedChampionId.ne(id));
    let told = Entity::update_many()
        .set(ActiveModel {
            announced_champion_id: Set(Some(id.to_string())),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(Column::Id.eq(&tournament.id))
        .filter(is_another)
        .exec(&engine.db)
        .await?;
    if told.rows_affected == 0 {
        return Ok(());
    }
    let event = BusinessEvent::TournamentFinished {
        tournament_id: tournament.id.clone(),
        title: tournament.title.clone(),
        champion_user_id: contact(entrants, teams, id),
        champion_name: champion.name.as_str().to_string(),
        participant_count: i64::try_from(entrants.len()).unwrap_or(i64::MAX),
        url: public_page(guild_id, &tournament.id),
    };
    announce(guild_id, &event);
    Ok(())
}
