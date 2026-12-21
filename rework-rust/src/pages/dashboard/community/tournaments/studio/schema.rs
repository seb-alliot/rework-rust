//! The format drawn as bricks: the entrants on the left, a column by depth, and
//! on each link the places that leave for the next brick.
use runique::prelude::*;

use super::{
    super::{
        answer::{Node, Phase, Places},
        labels::{phase_name, phase_summary, text_of},
    },
    MOST_PHASES,
    phases::{Cell, Flow, Schema, Slice},
    plays, short_range,
};
use crate::pages::dashboard::shared::translated_texts::{text, text_with};

/// In pixels, as `components/tournaments/schema.css` draws the bricks.
const BRICK_WIDTH: i64 = 208;
const BRICK_HEIGHT: i64 = 112;
const BETWEEN_COLUMNS: i64 = 72;
const BETWEEN_ROWS: i64 = 20;
/// Half of the `+` on the last column.
const MARGIN: i64 = 16;

#[derive(Serialize)]
pub struct SchemaPicture {
    width: i64,
    height: i64,
    links: Vec<Link>,
    entrants: Brick,
    phases: Vec<Brick>,
}

#[derive(Serialize)]
struct Link {
    path: String,
    /// The places that go through it.
    places: String,
    x: i64,
    y: i64,
    is_empty: bool,
}

#[derive(Serialize)]
struct Brick {
    number: usize,
    name: String,
    summary: String,
    plays: String,
    is_short: bool,
    /// Those who stop there.
    stops: Option<String>,
    /// Read out: the link is only drawn.
    from: String,
    left: i64,
    top: i64,
    is_shown: bool,
    /// It takes places already gone elsewhere.
    is_faulty: bool,
    remove: Option<String>,
    /// The bricks that can follow it.
    branch: Option<Branch>,
}

#[derive(Serialize)]
struct Branch {
    id: String,
    label: String,
    choices: Vec<BranchChoice>,
}

#[derive(Serialize)]
struct BranchChoice {
    label: String,
    description: String,
    icon: &'static str,
    step: String,
}

fn left(cell: Cell) -> i64 {
    cell.column * (BRICK_WIDTH + BETWEEN_COLUMNS)
}

fn top(cell: Cell) -> i64 {
    cell.row * (BRICK_HEIGHT + BETWEEN_ROWS)
}

impl SchemaPicture {
    pub fn of(
        phases: &[Phase],
        flow: &Flow,
        shown: usize,
        overlaps: &[usize],
        is_started: bool,
    ) -> Self {
        let schema = Schema::of(phases);
        let may_branch = !is_started && phases.len() < MOST_PHASES;
        let may_remove = !is_started && phases.len() > 1;
        let entrants = text("trn_studio_source_entrants");
        let source_name = |phase: &Phase| {
            phase.source.phase.map_or_else(
                || entrants.clone(),
                |from| phase_name(&phases[from].name, from),
            )
        };
        let links = phases
            .iter()
            .zip(&schema.phases)
            .zip(&flow.phases)
            .map(|((phase, cell), node)| {
                let before = schema.before(phase);
                let (x1, y1) = (left(before) + BRICK_WIDTH, top(before) + BRICK_HEIGHT / 2);
                let (x2, y2) = (left(*cell), top(*cell) + BRICK_HEIGHT / 2);
                let x = (x1 + x2) / 2;
                let first = phase.source.first;
                let last = if node.plays > 0 {
                    first + node.plays - 1
                } else {
                    phase.source.last
                };
                Link {
                    path: format!("M {x1} {y1} C {x} {y1}, {x} {y2}, {x2} {y2}"),
                    places: short_range(Places { first, last }),
                    x,
                    y: (y1 + y2) / 2,
                    is_empty: node.plays == 0,
                }
            })
            .collect();
        let bricks = phases
            .iter()
            .zip(&schema.phases)
            .zip(&flow.phases)
            .enumerate()
            .map(|(index, ((phase, cell), node))| {
                let name = phase_name(&phase.name, index);
                let from = text_of(
                    "trn_studio_from",
                    &[("first", phase.source.first), ("last", phase.source.last)],
                );
                Brick {
                    number: index + 1,
                    summary: phase_summary(phase),
                    from: from.replace("{source}", &source_name(phase)),
                    is_shown: index == shown,
                    is_faulty: overlaps.contains(&index),
                    remove: may_remove.then(|| text_with("trn_graph_remove", &[("name", &name)])),
                    branch: Branch::of(node, Some(index), &name).filter(|_| may_branch),
                    ..Brick::of(name, node, "trn_graph_stops", *cell)
                }
            })
            .collect();
        Self {
            width: schema.columns * (BRICK_WIDTH + BETWEEN_COLUMNS) - BETWEEN_COLUMNS + MARGIN,
            height: schema.rows * (BRICK_HEIGHT + BETWEEN_ROWS) - BETWEEN_ROWS,
            links,
            entrants: Brick {
                branch: Branch::of(&flow.entrants, None, &entrants).filter(|_| may_branch),
                ..Brick::of(
                    entrants.clone(),
                    &flow.entrants,
                    "trn_graph_idle",
                    schema.entrants,
                )
            },
            phases: bricks,
        }
    }
}

impl Brick {
    /// `stops`: the text of those who stop there.
    fn of(name: String, node: &Node, stops: &str, cell: Cell) -> Self {
        let places: Vec<_> = node
            .stops
            .iter()
            .map(|places| short_range(*places))
            .collect();
        Self {
            number: 0,
            name,
            summary: String::new(),
            plays: plays(node),
            is_short: node.plays < 2,
            stops: (!places.is_empty())
                .then(|| text_with(stops, &[("places", &places.join(", "))])),
            from: String::new(),
            left: left(cell),
            top: top(cell),
            is_shown: false,
            is_faulty: false,
            remove: None,
            branch: None,
        }
    }
}

impl Branch {
    /// `None` when nobody is left to play.
    fn of(node: &Node, from: Option<usize>, name: &str) -> Option<Self> {
        let source = from.map_or("entrants".to_owned(), |index| index.to_string());
        let choices: Vec<_> = node
            .slices()
            .into_iter()
            .map(|(slice, Places { first, last })| {
                let (label, description, icon) = match slice {
                    Slice::Top => (
                        text_of("trn_graph_choice_top", &[("count", last)]),
                        "trn_graph_choice_top_desc",
                        "trophy",
                    ),
                    Slice::Next => (
                        text_of("trn_graph_choice_next", &[("first", first), ("last", last)]),
                        "trn_graph_choice_next_desc",
                        "git-branch",
                    ),
                    Slice::All => (
                        text_of("trn_graph_choice_all", &[("count", last)]),
                        "trn_graph_choice_all_desc",
                        "users",
                    ),
                };
                BranchChoice {
                    label,
                    description: text(description),
                    icon,
                    step: format!("branch.{source}.{first}.{last}"),
                }
            })
            .collect();
        (!choices.is_empty()).then(|| Self {
            id: format!("branch-{source}"),
            label: text_with("trn_graph_branch", &[("name", name)]),
            choices,
        })
    }
}

/// The same in small, for the formats to pick: `tournaments/mini_graph.html`.
#[derive(Serialize)]
pub struct MiniSchema {
    width: i64,
    height: i64,
    entrants_x: i64,
    entrants_y: i64,
    phases: Vec<MiniBrick>,
}

#[derive(Serialize)]
struct MiniBrick {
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
