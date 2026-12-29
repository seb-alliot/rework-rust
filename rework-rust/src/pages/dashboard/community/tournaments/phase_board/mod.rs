//! A phase drawn from its format: brackets, tables and rounds. The same for a
//! tournament and for the preview of the studio.
mod cards;
mod pictures;

use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::{
    answer::{LayoutState, Node, PhaseKind, PhaseView, Registered, Stage, StageKind, TableRow},
    labels::{round_title, stage_title},
};
use pictures::{Round, Row, StagePicture, Table};

pub use pictures::{BoardPicture, Label};

/// What the boards of a page are drawn with.
pub struct Painter<'a> {
    avatars: HashMap<&'a str, &'a str>,
    zone: Tz,
    /// What the key of a match follows, for who may enter its result.
    match_address: Option<String>,
}

pub fn initial_of(name: &str) -> String {
    name.chars()
        .next()
        .map(|letter| letter.to_uppercase().to_string())
        .unwrap_or_default()
}

impl<'a> Painter<'a> {
    pub fn new(entrants: &'a [Registered], zone: Tz, match_address: Option<String>) -> Self {
        let avatars = entrants
            .iter()
            .filter_map(|entrant| Some((entrant.id.as_str(), entrant.avatar_url.as_deref()?)))
            .collect();
        Self {
            avatars,
            zone,
            match_address,
        }
    }

    /// For a page that only shows. `avatars`: the pictures by entrant.
    pub fn to_show(avatars: HashMap<&'a str, &'a str>, zone: Tz) -> Self {
        Self {
            avatars,
            zone,
            match_address: None,
        }
    }

    pub fn zone(&self) -> &Tz {
        &self.zone
    }

    pub fn draw(&self, view: &PhaseView) -> BoardPicture {
        let is_groups = view.kind == PhaseKind::Groups;
        let tables = if is_groups { view.stages.len() } else { 1 };
        let cuts = qualifying_ranks(&view.flow, tables.max(1) as i64);
        BoardPicture {
            is_ignored: view.layout == LayoutState::Ignored,
            is_groups,
            stages: view
                .stages
                .iter()
                .filter(|stage| !stage.rounds.is_empty())
                .map(|stage| {
                    let is_bracket = stage.kind == StageKind::Bracket;
                    StagePicture {
                        title: stage_title(stage, view.kind),
                        shows_title: is_groups || !is_bracket || view.stages.len() > 1,
                        table: stage
                            .table
                            .as_ref()
                            .map(|rows| self.table(stage.kind, rows, &cuts)),
                        tree: is_bracket.then(|| self.tree(stage)),
                        rounds: if is_bracket {
                            Vec::new()
                        } else {
                            self.rounds(stage)
                        },
                    }
                })
                .collect(),
        }
    }

    fn table(&self, kind: StageKind, rows: &[TableRow], cuts: &[i64]) -> Table {
        Table {
            kind: match kind {
                StageKind::Points => "points",
                StageKind::Swiss => "swiss",
                _ => "group",
            },
            rows: rows
                .iter()
                .map(|row| Row {
                    rank: row.rank,
                    entrant: self.label(Some(&row.entrant), ""),
                    is_cut: cuts.contains(&row.rank),
                    record: format!("{}-{}", row.wins, row.losses),
                    sets: format!("{}-{}", row.sets_won, row.sets_lost),
                    played: row.played,
                    wins: row.wins,
                    points: row.points,
                    buchholz: row.buchholz,
                })
                .collect(),
        }
    }

    fn rounds(&self, stage: &Stage) -> Vec<Round> {
        stage
            .rounds
            .iter()
            .enumerate()
            .map(|(index, round)| Round {
                title: round_title(stage, index),
                cards: round
                    .iter()
                    .enumerate()
                    .map(|(lobby, played)| self.card(played, lobby))
                    .collect(),
            })
            .collect()
    }
}

/// The ranks after which a ranking leads elsewhere. Several tables share a slice
/// rank by rank: no mark when it doesn't fall right, rather than a wrong one.
fn qualifying_ranks(node: &Node, tables: i64) -> Vec<i64> {
    let ends: Vec<_> = node
        .routes
        .iter()
        .flat_map(|route| [route.places.first - 1, route.places.last])
        .filter(|rank| *rank > 0 && *rank < node.plays)
        .collect();
    if ends.iter().any(|rank| rank % tables != 0) {
        return Vec::new();
    }
    ends.into_iter().map(|rank| rank / tables).collect()
}
