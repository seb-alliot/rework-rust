//! The parts of a board, as its template draws them.
use runique::prelude::*;

/// As `components/tournaments/board.html` takes it.
#[derive(Serialize)]
pub struct BoardPicture {
    pub(super) is_ignored: bool,
    pub(super) is_groups: bool,
    pub(super) stages: Vec<StagePicture>,
}

#[derive(Serialize)]
pub(super) struct StagePicture {
    pub(super) title: String,
    pub(super) shows_title: bool,
    pub(super) table: Option<Table>,
    /// Instead of `rounds`.
    pub(super) tree: Option<Tree>,
    pub(super) rounds: Vec<Round>,
}

#[derive(Serialize)]
pub(super) struct Table {
    /// `points`, `swiss` or `group`.
    pub(super) kind: &'static str,
    pub(super) rows: Vec<Row>,
}

#[derive(Serialize)]
pub(super) struct Row {
    pub(super) rank: i64,
    pub(super) entrant: Label,
    /// The ranking below goes elsewhere.
    pub(super) is_cut: bool,
    pub(super) record: String,
    pub(super) sets: String,
    pub(super) played: i64,
    pub(super) wins: i64,
    pub(super) points: i64,
    pub(super) buchholz: i64,
}

#[derive(Serialize)]
pub(super) struct Round {
    pub(super) title: String,
    pub(super) cards: Vec<Card>,
}

#[derive(Serialize)]
pub(super) struct Tree {
    pub(super) width: f64,
    pub(super) height: f64,
    pub(super) lines: Vec<String>,
    pub(super) rounds: Vec<TreeRound>,
}

#[derive(Serialize)]
pub(super) struct TreeRound {
    pub(super) title: String,
    pub(super) left: f64,
    /// The one shown on a phone: being played.
    pub(super) is_shown: bool,
    pub(super) is_all_byes: bool,
    pub(super) spots: Vec<Spot>,
}

#[derive(Serialize)]
pub(super) struct Spot {
    pub(super) top: f64,
    pub(super) card: Card,
}

#[derive(Serialize)]
pub struct Card {
    pub(super) is_lobby: bool,
    pub(super) number: String,
    pub(super) title: String,
    pub(super) aria_label: String,
    /// Empty when it only shows.
    pub(super) href: String,
    pub(super) status: &'static str,
    pub(super) schedule: String,
    pub(super) slots: Vec<Label>,
}

/// A place of a match, or a line of a table.
#[derive(Serialize)]
pub struct Label {
    /// Lights up their matches; empty for a place kept.
    pub(super) entrant: String,
    pub label: String,
    pub(super) is_empty: bool,
    pub avatar_url: String,
    pub(super) initial: String,
    pub withdrawn: bool,
    pub seed: String,
    pub(super) winner: bool,
    pub(super) lost: bool,
    pub(super) score: String,
}
