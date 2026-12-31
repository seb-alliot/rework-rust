//! The board of a tournament, worked out at each reading from its phases, its
//! entrants and the results the staff entered (`packages/shared/src/tournaments`):
//! nothing of it is stored.
mod build;
pub mod draw;
mod elimination;
mod flow;
mod groups;
mod lobbies;
pub mod phases;
mod play;
mod shared_text;
mod swiss;
mod tally;

use runique::prelude::{HashMap, Serialize};

pub use self::{
    build::build,
    flow::Node,
    lobbies::{HEATS, POINTS},
    play::are_places,
    shared_text::SharedText,
    swiss::round_count as swiss_rounds,
};

fn is_false(value: &bool) -> bool {
    !value
}

#[derive(Clone, Serialize)]
pub struct Entrant {
    pub id: SharedText,
    pub name: SharedText,
    /// Its place among the entrants of the phase, 1 for the best.
    pub seed: i64,
    /// A place kept for someone who will qualify, or a name not drawn yet.
    #[serde(skip_serializing_if = "is_false")]
    pub placeholder: bool,
    /// Gave up: the matches not played yet go to the opponents.
    #[serde(skip_serializing_if = "is_false")]
    pub withdrawn: bool,
}

/// A result the staff entered. It counts while the entrants written with it
/// are still those of the match.
pub struct Stored {
    pub phase: i32,
    pub stage: String,
    pub round: i32,
    pub position: i32,
    pub entrant_ids: Vec<String>,
    /// Duel: the sets each one won. Lobby: the place of each one.
    pub scores: Vec<i64>,
}

#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Duel,
    Heat,
}

#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Waiting,
    Ready,
    Done,
    Bye,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Schedule {
    pub starts_at: Option<String>,
    pub place: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Match {
    pub phase: usize,
    pub stage: String,
    pub round: usize,
    pub position: usize,
    /// Counted over the whole tournament.
    pub number: i64,
    pub kind: Kind,
    pub best_of: i64,
    /// In a duel, `None` is a free pass or a winner not known yet.
    pub slots: Vec<Option<Entrant>>,
    pub scores: Option<Vec<i64>>,
    /// Which slot won the duel, or came first in the lobby.
    pub winner: Option<usize>,
    pub status: Status,
    /// Settled without being played.
    #[serde(skip_serializing_if = "is_false")]
    pub forfeit: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub schedule: Option<Schedule>,
}

impl Match {
    fn is_settled(&self) -> bool {
        matches!(self.status, Status::Done | Status::Bye)
    }

    /// The two players of a duel where both are known.
    fn players(&self) -> Option<(&Entrant, &Entrant)> {
        match self.slots.as_slice() {
            [Some(one), Some(two)] => Some((one, two)),
            _ => None,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub entrant: Entrant,
    pub rank: usize,
    #[serde(flatten)]
    pub tally: tally::Tally,
    pub points: i64,
    /// Swiss rounds: the wins of the opponents met.
    pub buchholz: i64,
}

#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum StageKind {
    Bracket,
    Group,
    Swiss,
    Points,
    Heats,
}

#[derive(Serialize)]
pub struct Stage {
    /// `W`, `L`, `GF`, `P3`, `G0`…, `S`, `P` or `H`.
    pub id: String,
    pub kind: StageKind,
    pub rounds: Vec<Vec<Match>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub table: Option<Vec<Row>>,
}

impl Stage {
    fn matches(&self) -> impl Iterator<Item = &Match> {
        self.rounds.iter().flatten()
    }
}

/// What became of the matches the staff picked by hand.
#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LayoutState {
    Auto,
    Manual,
    /// They don't hold every entrant.
    Ignored,
}

#[derive(Serialize)]
pub struct PhaseView {
    pub index: usize,
    pub kind: &'static str,
    pub name: String,
    pub entrants: Vec<Entrant>,
    pub known: bool,
    pub complete: bool,
    pub layout: LayoutState,
    pub stages: Vec<Stage>,
    pub flow: Node,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Standing {
    pub entrant: Entrant,
    /// `None` while they still play.
    pub placement: Option<i64>,
    pub wins: i64,
    pub losses: i64,
    pub sets_won: i64,
    pub sets_lost: i64,
    pub points: i64,
}

#[derive(Serialize)]
pub struct Board {
    pub phases: Vec<PhaseView>,
    pub standings: Vec<Standing>,
    pub champion: Option<Entrant>,
    pub complete: bool,
}

/// Every match of `phases`, in their order.
fn matches_of(phases: &[PhaseView]) -> impl Iterator<Item = &Match> {
    phases
        .iter()
        .flat_map(|phase| &phase.stages)
        .flat_map(Stage::matches)
}

impl Board {
    /// How many matches are played, and how many there are, free passes left
    /// out.
    pub fn progress(&self) -> (usize, usize) {
        let to_play = || matches_of(&self.phases).filter(|one| one.status != Status::Bye);
        let played = to_play().filter(|one| one.status == Status::Done).count();
        (played, to_play().count())
    }

    /// The seeds by entrant, without the names not drawn yet.
    pub fn seeds(&self) -> HashMap<&str, i64> {
        self.standings
            .iter()
            .map(|standing| &standing.entrant)
            .filter(|entrant| !entrant.placeholder)
            .map(|entrant| (entrant.id.as_str(), entrant.seed))
            .collect()
    }

    /// The match at that place; `None` for one that isn't there.
    pub fn find(&self, phase: i32, stage: &str, round: i32, position: i32) -> Option<&Match> {
        let phase = self.phases.get(usize::try_from(phase).ok()?)?;
        let stage = phase.stages.iter().find(|one| one.id == stage)?;
        let round = usize::try_from(round).ok()?.checked_sub(1)?;
        let position = usize::try_from(position).ok()?;
        let mut matches = stage.rounds.get(round)?.iter();
        matches.find(|one| one.position == position)
    }

    /// The same, to change it; `None` for one that no longer exists.
    pub fn match_at(
        &mut self,
        phase: i32,
        stage: &str,
        round: i32,
        position: i32,
    ) -> Option<&mut Match> {
        let position = usize::try_from(position).ok()?;
        self.phases
            .get_mut(usize::try_from(phase).ok()?)?
            .stages
            .iter_mut()
            .find(|one| one.id == stage)?
            .rounds
            .get_mut(usize::try_from(round).ok()?.checked_sub(1)?)?
            .iter_mut()
            .find(|one| one.position == position)
    }

    /// No match is played during the draw, even between names already out.
    pub fn hold(&mut self) {
        self.phases
            .iter_mut()
            .flat_map(|phase| &mut phase.stages)
            .flat_map(|stage| &mut stage.rounds)
            .flatten()
            .filter(|one| one.status == Status::Ready)
            .for_each(|one| one.status = Status::Waiting);
    }
}
