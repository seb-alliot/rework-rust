//! The entrants and the board of tournaments, read together whatever their
//! number.
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::DerivePartialModel;

use super::board::{
    self, Board, Entrant, Stored,
    draw::{self, Draw},
    phases,
};
use base_database::db::now;
use entities_community_life::{
    tournament, tournament_entrant as entrant, tournament_result as result,
};

pub const RUNNING: &str = "RUNNING";
pub const FINISHED: &str = "FINISHED";

/// An entrant of a tournament.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "entrant::Entity")]
pub struct Entered {
    pub id: String,
    tournament_id: String,
    pub user_id: Option<String>,
    pub name: String,
    seed: i32,
    pub withdrawn_at: Option<NaiveDateTime>,
    created_at: NaiveDateTime,
}

/// The result of a match.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "result::Entity")]
struct Played {
    tournament_id: String,
    phase: i32,
    stage: String,
    round: i32,
    position: i32,
    entrant_ids: Option<Vec<String>>,
    scores: Option<Vec<i32>>,
}

pub struct Loaded {
    /// By seed.
    pub entrants: Vec<Entered>,
    pub board: Board,
    /// While the names are drawn live: the board only shows those already out.
    pub draw: Option<Draw>,
}

impl Loaded {
    fn of(tournament: &tournament::Model, mut entrants: Vec<Entered>, results: &[Stored]) -> Self {
        entrants.sort_by(|one, two| {
            let rank = |entrant: &Entered| (entrant.seed, entrant.created_at);
            Ord::cmp(&rank(one), &rank(two)).then_with(|| Ord::cmp(&one.id, &two.id))
        });
        let seeded: Vec<Entrant> = entrants
            .iter()
            .zip(1..)
            .map(|(entrant, seed)| Entrant {
                id: entrant.id.as_str().into(),
                name: entrant.name.as_str().into(),
                seed,
                placeholder: false,
                withdrawn: entrant.withdrawn_at.is_some(),
            })
            .collect();
        let phases = phases::read(&tournament.phases);
        let starts_at = tournament
            .draw_starts_at
            .filter(|_| tournament.status == RUNNING);
        let draw = draw::state(starts_at, tournament.draw_step_ms, seeded.len(), now());
        let board = match &draw {
            Some(draw) => {
                let shown = draw::hide_undrawn_names(seeded, draw.revealed);
                let mut board = board::build(&phases, &shown, results);
                board.hold();
                board
            }
            None => board::build(&phases, &seeded, results),
        };
        Self {
            entrants,
            board,
            draw,
        }
    }
}

fn stored(result: Played) -> (String, Stored) {
    let scores = result.scores.unwrap_or_default();
    let stored = Stored {
        phase: result.phase,
        stage: result.stage,
        round: result.round,
        position: result.position,
        entrant_ids: result.entrant_ids.unwrap_or_default(),
        scores: scores.into_iter().map(i64::from).collect(),
    };
    (result.tournament_id, stored)
}

/// The board of each of `tournaments`, by identifier.
pub async fn load(
    db: &ADb,
    tournaments: &[&tournament::Model],
) -> Result<HashMap<String, Loaded>, DbErr> {
    if tournaments.is_empty() {
        return Ok(HashMap::new());
    }
    let ids: Vec<&str> = tournaments.iter().map(|one| one.id.as_str()).collect();
    let (entrants, results) = tokio::try_join!(
        entrant::Entity::find()
            .filter(entrant::Column::TournamentId.is_in(ids.iter().copied()))
            .into_partial_model::<Entered>()
            .all(db),
        result::Entity::find()
            .filter(result::Column::TournamentId.is_in(ids.iter().copied()))
            .into_partial_model::<Played>()
            .all(db),
    )?;
    let mut entrants_of: HashMap<String, Vec<Entered>> = HashMap::new();
    for entrant in entrants {
        let tournament_id = entrant.tournament_id.clone();
        entrants_of.entry(tournament_id).or_default().push(entrant);
    }
    let mut results_of: HashMap<String, Vec<Stored>> = HashMap::new();
    for (tournament_id, stored) in results.into_iter().map(stored) {
        results_of.entry(tournament_id).or_default().push(stored);
    }
    Ok(tournaments
        .iter()
        .map(|tournament| {
            let id = tournament.id.as_str();
            let entrants = entrants_of.remove(id).unwrap_or_default();
            let results = results_of.remove(id).unwrap_or_default();
            (id.to_string(), Loaded::of(tournament, entrants, &results))
        })
        .collect())
}
