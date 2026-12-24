//! The board: the matches, the stages, the standings.
use runique::prelude::*;

use super::{
    entrants::Entrant,
    tournament::{Node, PhaseKind},
};

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum MatchKind {
    Duel,
    Heat,
}

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum MatchStatus {
    Waiting,
    Ready,
    Done,
    Bye,
}

impl MatchStatus {
    pub fn name(self) -> &'static str {
        match self {
            Self::Waiting => "waiting",
            Self::Ready => "ready",
            Self::Done => "done",
            Self::Bye => "bye",
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Match {
    pub phase: usize,
    pub stage: String,
    pub round: i64,
    pub position: i64,
    pub number: i64,
    pub kind: MatchKind,
    pub best_of: i64,
    pub slots: Vec<Option<Entrant>>,
    /// Sets won by each in a duel, the place of each in a lobby.
    pub scores: Option<Vec<i64>>,
    pub winner: Option<usize>,
    pub status: MatchStatus,
    #[serde(default)]
    pub forfeit: bool,
    pub schedule: Option<Schedule>,
}

impl Match {
    /// Sets to win.
    pub fn need(&self) -> i64 {
        self.best_of / 2 + 1
    }

    /// Where the bot takes its result: `results/{…}`.
    pub fn path(&self) -> String {
        let Self {
            phase,
            stage,
            round,
            position,
            ..
        } = self;
        format!("{phase}/{stage}/{round}/{position}")
    }

    /// The same in the address of the page.
    pub fn key(&self) -> String {
        self.path().replace('/', "-")
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Schedule {
    pub starts_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub place: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TableRow {
    pub entrant: Entrant,
    pub rank: i64,
    pub played: i64,
    pub wins: i64,
    pub losses: i64,
    pub sets_won: i64,
    pub sets_lost: i64,
    pub points: i64,
    /// The wins of the opponents met.
    pub buchholz: i64,
}

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum StageKind {
    Bracket,
    Group,
    Swiss,
    Points,
    Heats,
}

#[derive(Deserialize)]
pub struct Stage {
    /// `W`, `L`, `GF`, `P3`, `G0`…, `S`, `P` or `H`.
    pub id: String,
    pub kind: StageKind,
    pub rounds: Vec<Vec<Match>>,
    pub table: Option<Vec<TableRow>>,
}

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum LayoutState {
    Auto,
    Manual,
    /// The matches picked by hand no longer hold every player.
    Ignored,
}

#[derive(Deserialize)]
pub struct PhaseView {
    pub kind: PhaseKind,
    pub name: String,
    pub entrants: Vec<Entrant>,
    pub known: bool,
    pub complete: bool,
    pub layout: LayoutState,
    pub stages: Vec<Stage>,
    pub flow: Node,
}

impl PhaseView {
    pub fn matches(&self) -> impl Iterator<Item = &Match> {
        self.stages
            .iter()
            .flat_map(|stage| stage.rounds.iter().flatten())
    }
}

#[derive(Deserialize)]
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

#[derive(Deserialize)]
pub struct Board {
    pub phases: Vec<PhaseView>,
    pub standings: Vec<Standing>,
    pub champion: Option<Entrant>,
    pub complete: bool,
}

impl Board {
    /// Those whose players are known, the scheduled ones first.
    pub fn agenda(&self) -> Vec<&Match> {
        let mut ready: Vec<_> = self
            .phases
            .iter()
            .flat_map(PhaseView::matches)
            .filter(|played| played.status == MatchStatus::Ready)
            .collect();
        ready.sort_by_key(|played| {
            let date = played
                .schedule
                .as_ref()
                .and_then(|schedule| schedule.starts_at);
            (
                date.map_or(i64::MAX, |date| date.timestamp()),
                played.number,
            )
        });
        ready
    }
}

/// A live draw: the names come out one by one.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Draw {
    pub starts_at: DateTime<Utc>,
    pub step_ms: i64,
    pub total: i64,
    pub revealed: i64,
}
