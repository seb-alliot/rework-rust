//! The engine of the tournaments, without database nor Discord, as the bot's
//! `tournament/bracket.ts`: from the seeds and the scores written down, it
//! works out the whole board again (who plays which match, who goes on, who
//! is out) and the ranking.
//!
//! A score only counts while the two players written with it are still those
//! of the match: correcting a result upstream makes the following matches
//! void without anything to erase.
mod elimination;
mod groups;
mod matches;
mod settings;

use std::{ops::Deref, sync::Arc};

use runique::{
    prelude::{Serialize, serde_json::Value},
    serde::Serializer,
};

use elimination::{bracket_slots, double_elimination, knockout};
use groups::{GroupRow, Tally, by_record, group_stage, tally};
use matches::Board;
use settings::Settings;

pub(super) use matches::Match;
pub(super) use settings::settings_in;

/// A player or a team, shared by all the places of the board it stands in.
#[derive(Clone)]
pub(super) struct Entrant(Arc<SignedUp>);

impl Entrant {
    pub(super) fn new(signed_up: SignedUp) -> Self {
        Self(Arc::new(signed_up))
    }
}

impl Deref for Entrant {
    type Target = SignedUp;

    fn deref(&self) -> &SignedUp {
        &self.0
    }
}

impl Serialize for Entrant {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.as_ref().serialize(serializer)
    }
}

#[derive(Serialize)]
pub(super) struct SignedUp {
    pub id: String,
    pub name: String,
    pub seed: i32,
    pub members: Vec<String>,
}

/// A score as the database holds it.
pub(super) struct Stored<'a> {
    pub stage: &'a str,
    pub round: i32,
    pub position: i32,
    pub player1_id: &'a str,
    pub player2_id: &'a str,
    pub score1: i32,
    pub score2: i32,
    pub sets: Option<&'a Value>,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Status {
    Waiting,
    Ready,
    Live,
    Done,
    Bye,
}

#[derive(Serialize)]
pub(super) struct Stage {
    /// `W`, `L`, `GF`, `P3`, `PO` or `G0`…`Gn`.
    pub id: String,
    kind: &'static str,
    pub rounds: Vec<Vec<Match>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    table: Option<Vec<GroupRow>>,
}

#[derive(Serialize)]
pub(super) struct Standing {
    entrant: Entrant,
    /// `None` while still in the running.
    placement: Option<usize>,
    #[serde(flatten)]
    tally: Tally,
}

#[derive(Serialize)]
pub(super) struct Tournament {
    pub settings: Settings,
    pub entrants: Vec<Entrant>,
    pub stages: Vec<Stage>,
    standings: Vec<Standing>,
    champion: Option<Entrant>,
}

impl Tournament {
    /// The first three places, each with who holds it.
    pub fn podium(&self) -> impl Iterator<Item = (usize, &str)> {
        let placed = self
            .standings
            .iter()
            .filter_map(|row| Some((row.placement?, row.entrant.name.as_str())));
        placed.filter(|(place, _)| *place <= 3)
    }
}

/// Works the whole tournament out again. `entrants` only holds those who have
/// a seed.
pub(super) fn build(
    settings: Settings,
    entrants: Vec<Entrant>,
    results: &[Stored<'_>],
) -> Tournament {
    let mut board = Board::new(results);
    let stages = if entrants.len() < 2 {
        Vec::new()
    } else {
        match settings.format {
            "DOUBLE" => double_elimination(&mut board, &entrants, &settings),
            "GROUPS" => group_stage(&mut board, &entrants, &settings),
            _ => knockout(&mut board, "W", bracket_slots(&entrants), &settings),
        }
    };

    let totals = tally(
        stages
            .iter()
            .flat_map(|stage| stage.rounds.iter().flatten()),
    );
    let keys = &board.elimination;
    // The place is 1 plus those who went further, counting those still in the
    // running: they will end ahead.
    let placement = |entrant: &Entrant| -> Option<usize> {
        let key = *keys.get(&entrant.id)?;
        let ahead = entrants
            .iter()
            .filter(|other| keys.get(&other.id).is_none_or(|other| *other > key))
            .count();
        Some(1 + ahead)
    };
    let mut standings: Vec<Standing> = entrants
        .iter()
        .map(|entrant| Standing {
            entrant: entrant.clone(),
            placement: placement(entrant),
            tally: totals.get(entrant.id.as_str()).copied().unwrap_or_default(),
        })
        .collect();
    standings.sort_by(|first, second| {
        first
            .placement
            .unwrap_or(0)
            .cmp(&second.placement.unwrap_or(0))
            .then_with(|| by_record(&totals, &first.entrant, &second.entrant))
    });

    let mut leaders = standings.iter().filter(|row| row.placement == Some(1));
    let champion = match (leaders.next(), leaders.next()) {
        (Some(leader), None) => Some(leader.entrant.clone()),
        _ => None,
    };
    Tournament {
        settings,
        entrants,
        stages,
        standings,
        champion,
    }
}

pub(super) fn find_match<'a>(
    tournament: &'a Tournament,
    stage: &str,
    round: usize,
    position: usize,
) -> Option<&'a Match> {
    tournament
        .stages
        .iter()
        .find(|shown| shown.id == stage)?
        .rounds
        .get(round.checked_sub(1)?)?
        .iter()
        .find(|played| played.position == position)
}
