//! The standings and the champion.
use runique::prelude::*;

use crate::{
    answer::Board,
    phase_board::{Label, Painter},
};
use pages_core::dashboard::shared::writing::translated_texts::text;

#[derive(Serialize)]
pub(super) struct Champion {
    pub(super) name: String,
    pub(super) avatar_url: String,
}

#[derive(Serialize)]
pub struct Standings {
    headers: Vec<String>,
    rows: Vec<Standing>,
    is_complete: bool,
}

#[derive(Serialize)]
struct Standing {
    placement: String,
    first: bool,
    entrant: Label,
    record: String,
    sets: String,
    points: i64,
}

pub fn standings(board: &Board, painter: &Painter) -> Standings {
    let headers = [
        "trn_col_place",
        "trn_col_entrant",
        "trn_col_record",
        "trn_col_sets",
        "trn_col_points",
    ];
    Standings {
        headers: headers.map(text).to_vec(),
        rows: board
            .standings
            .iter()
            .map(|standing| Standing {
                placement: standing
                    .placement
                    .map_or_else(|| "-".to_owned(), |place| place.to_string()),
                first: standing.placement == Some(1),
                entrant: painter.label(Some(&standing.entrant), ""),
                record: format!("{}-{}", standing.wins, standing.losses),
                sets: format!("{}-{}", standing.sets_won, standing.sets_lost),
                points: standing.points,
            })
            .collect(),
        is_complete: board.complete,
    }
}
