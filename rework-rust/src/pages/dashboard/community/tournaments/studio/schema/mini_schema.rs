//! The format drawn small.
use runique::prelude::*;

use crate::{
    answer::Phase,
    studio::phases::{Cell, Schema},
};

/// The same in small, for the formats to pick: `tournaments/mini_graph.html`.
#[derive(Serialize)]
pub struct MiniSchema {
    width: i64,
    height: i64,
    entrants_x: i64,
    entrants_y: i64,
    pub(super) phases: Vec<MiniBrick>,
}

#[derive(Serialize)]
pub(super) struct MiniBrick {
    connector: String,
    x: i64,
    y: i64,
    width: i64,
    height: i64,
    kind: &'static str,
}

const MINI_WIDTH: i64 = 34;

const MINI_HEIGHT: i64 = 22;

const MINI_COLUMN: i64 = 48;

const MINI_ROW: i64 = 28;

const MINI_MARGIN: i64 = 4;

/// Half of the dot of the entrants.
const MINI_DOT: i64 = 4;

/// Between the dot and the first brick.
const MINI_START: i64 = 24;

impl MiniSchema {
    pub fn of(phases: &[Phase]) -> Self {
        let schema = Schema::of(phases);
        let left = |cell: Cell| MINI_MARGIN + MINI_START + (cell.column - 1) * MINI_COLUMN;
        let top = |cell: Cell| MINI_MARGIN + cell.row * MINI_ROW;
        let last = Cell {
            column: schema.columns - 1,
            row: schema.rows - 1,
        };
        Self {
            width: left(last) + MINI_WIDTH + MINI_MARGIN,
            height: top(last) + MINI_HEIGHT + MINI_MARGIN,
            entrants_x: MINI_MARGIN + MINI_DOT,
            entrants_y: top(schema.entrants) + MINI_HEIGHT / 2,
            phases: phases
                .iter()
                .zip(&schema.phases)
                .map(|(phase, cell)| {
                    let before = schema.before(phase);
                    let x1 = if before.column == 0 {
                        MINI_MARGIN + 2 * MINI_DOT
                    } else {
                        left(before) + MINI_WIDTH
                    };
                    let y1 = top(before) + MINI_HEIGHT / 2;
                    let (x, y) = (left(*cell), top(*cell));
                    let (middle, y2) = ((x1 + x) / 2, y + MINI_HEIGHT / 2);
                    MiniBrick {
                        connector: format!("M {x1} {y1} C {middle} {y1}, {middle} {y2}, {x} {y2}"),
                        x,
                        y,
                        width: MINI_WIDTH,
                        height: MINI_HEIGHT,
                        kind: phase.kind.id(),
                    }
                })
                .collect(),
        }
    }
}
