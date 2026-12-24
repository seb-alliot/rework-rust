//! The tournaments of the server, as the bot answers them. The bot works out the
//! whole board at each reading: nothing here is a rule of the game.
mod board;
mod entrants;
mod tournament;

use runique::prelude::*;

pub use board::{
    Board, Draw, LayoutState, Match, MatchKind, MatchStatus, PhaseView, Schedule, Stage, StageKind,
    TableRow,
};
pub use entrants::{Change, Entrant, History, Player, Registered};
pub use tournament::{
    Layout, Listed, Node, Phase, PhaseKind, Places, Route, Source, Status, Tournament,
};

/// `/tournaments`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Answer {
    pub tournaments: Vec<Listed>,
    pub can_create_events: Option<bool>,
}

/// `/tournaments/{id}`.
#[derive(Deserialize)]
pub struct Detail {
    pub tournament: Tournament,
    pub entrants: Vec<Registered>,
    #[serde(default)]
    pub waiters: Vec<Player>,
    pub board: Board,
    pub draw: Option<Draw>,
}
