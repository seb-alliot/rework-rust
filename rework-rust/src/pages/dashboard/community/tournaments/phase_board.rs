//! A phase drawn from its format: brackets, tables and rounds. The same for a
//! tournament and for the preview of the studio.
use chrono_tz::Tz;
use runique::prelude::*;

use super::{
    answer::{
        Entrant, LayoutState, Match, MatchKind, MatchStatus, Node, PhaseKind, PhaseView,
        Registered, Stage, StageKind, TableRow,
    },
    labels::{duel_mark, match_number, round_title, schedule_text, stage_title, text_of},
};
use crate::pages::dashboard::shared::translated_texts::{text, text_with};

/// In pixels, as `components/tournaments/match_card.css` draws them.
const CARD_WIDTH: f64 = 208.0;
const CARD_HEIGHT: f64 = 67.0;
const CARD_HEIGHT_WITH_TIME: f64 = 87.0;
const BETWEEN_CARDS: f64 = 16.0;
const BETWEEN_ROUNDS: f64 = 48.0;

/// As `components/tournaments/board.html` takes it.
#[derive(Serialize)]
pub struct BoardPicture {
    is_ignored: bool,
    is_groups: bool,
    stages: Vec<StagePicture>,
}

#[derive(Serialize)]
struct StagePicture {
    title: String,
    shows_title: bool,
    table: Option<Table>,
    /// Instead of `rounds`.
    tree: Option<Tree>,
    rounds: Vec<Round>,
}

#[derive(Serialize)]
struct Table {
    /// `points`, `swiss` or `group`.
    kind: &'static str,
    rows: Vec<Row>,
}

#[derive(Serialize)]
struct Row {
    rank: i64,
    entrant: Label,
    /// The ranking below goes elsewhere.
    is_cut: bool,
    record: String,
    sets: String,
    played: i64,
    wins: i64,
    points: i64,
    buchholz: i64,
}

#[derive(Serialize)]
struct Round {
    title: String,
    cards: Vec<Card>,
}

#[derive(Serialize)]
struct Tree {
    width: f64,
    height: f64,
    lines: Vec<String>,
    rounds: Vec<TreeRound>,
}

#[derive(Serialize)]
struct TreeRound {
    title: String,
    left: f64,
    /// The one shown on a phone: being played.
    is_shown: bool,
    is_all_byes: bool,
    spots: Vec<Spot>,
}

#[derive(Serialize)]
struct Spot {
    top: f64,
    card: Card,
}

#[derive(Serialize)]
pub struct Card {
    is_lobby: bool,
    number: String,
    title: String,
    aria_label: String,
    /// Empty when it only shows.
    href: String,
    status: &'static str,
    schedule: String,
    slots: Vec<Label>,
}

/// A place of a match, or a line of a table.
#[derive(Serialize)]
pub struct Label {
    /// Lights up their matches; empty for a place kept.
    entrant: String,
    pub label: String,
    is_empty: bool,
    pub avatar_url: String,
    initial: String,
    pub withdrawn: bool,
    pub seed: String,
    winner: bool,
    lost: bool,
    score: String,
}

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

    pub fn match_href(&self, played: &Match) -> String {
        match &self.match_address {
            Some(address) => format!("{address}{}", played.key()),
            None => String::new(),
        }
    }

    pub fn avatar(&self, id: &str) -> String {
        self.avatars
            .get(id)
            .map(|url| (*url).to_owned())
            .unwrap_or_default()
    }

    /// `empty`: what is written when nobody is there.
    pub fn label(&self, entrant: Option<&Entrant>, empty: &str) -> Label {
        let known = entrant.filter(|entrant| !entrant.placeholder);
        let label = match entrant {
            None => empty.to_owned(),
            Some(entrant) if entrant.placeholder && entrant.name.is_empty() => {
                text_of("trn_placeholder", &[("seed", entrant.seed)])
            }
            Some(entrant) => entrant.name.clone(),
        };
        Label {
            entrant: known.map(|entrant| entrant.id.clone()).unwrap_or_default(),
            avatar_url: known
                .map(|entrant| self.avatar(&entrant.id))
                .unwrap_or_default(),
            initial: known
                .map(|entrant| initial_of(&entrant.name))
                .unwrap_or_default(),
            is_empty: known.is_none(),
            withdrawn: entrant.is_some_and(|entrant| entrant.withdrawn),
            seed: known
                .map(|entrant| entrant.seed.to_string())
                .unwrap_or_default(),
            label,
            winner: false,
            lost: false,
            score: String::new(),
        }
    }

    pub fn draw(&self, view: &PhaseView) -> BoardPicture {
        let is_groups = view.kind == PhaseKind::Groups;
        let tables = if is_groups { view.stages.len() } else { 1 };
        let cuts = cuts(&view.flow, tables.max(1) as i64);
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

    /// `lobby`: its place in the round.
    fn card(&self, played: &Match, lobby: usize) -> Card {
        let is_lobby = played.kind == MatchKind::Heat;
        let is_bye = played.status == MatchStatus::Bye;
        let empty = text(if is_bye { "trn_bye" } else { "trn_tbd" });
        let mut slots: Vec<_> = played
            .slots
            .iter()
            .enumerate()
            .map(|(index, slot)| {
                let place = played.scores.as_ref().and_then(|scores| scores.get(index));
                let mut label = self.label(slot.as_ref(), &empty);
                label.winner = played.winner == Some(index);
                label.lost = played.status == MatchStatus::Done
                    && played.winner.is_some_and(|winner| winner != index);
                label.score = if is_lobby {
                    place.map(i64::to_string).unwrap_or_default()
                } else {
                    duel_mark(played, index)
                };
                (
                    place.copied().filter(|_| is_lobby).unwrap_or_default(),
                    label,
                )
            })
            .collect();
        // The players of a lobby in the order they finished.
        slots.sort_by_key(|(place, _)| *place);
        let slots: Vec<_> = slots.into_iter().map(|(_, label)| label).collect();
        let title = if is_lobby {
            text_of("trn_lobby", &[("n", lobby as i64 + 1)])
        } else {
            match_number(played.number)
        };
        let aria_label = if is_lobby {
            text_of(
                "trn_heat_aria",
                &[("lobby", lobby as i64 + 1), ("number", played.number)],
            )
        } else {
            let name_of = |index: usize| slots.get(index).map_or("", |slot| slot.label.as_str());
            text_with(
                "trn_match_aria",
                &[
                    ("number", &played.number.to_string()),
                    ("a", name_of(0)),
                    ("b", name_of(1)),
                ],
            )
        };
        Card {
            is_lobby,
            number: played.number.to_string(),
            title,
            aria_label,
            href: if is_bye {
                String::new()
            } else {
                self.match_href(played)
            },
            status: played.status.name(),
            schedule: schedule_text(played.schedule.as_ref(), &self.zone),
            slots,
        }
    }

    /// Each match between the two that lead to it.
    fn tree(&self, stage: &Stage) -> Tree {
        let has_times = stage
            .rounds
            .iter()
            .flatten()
            .any(|played| !schedule_text(played.schedule.as_ref(), &self.zone).is_empty());
        let card_height = if has_times {
            CARD_HEIGHT_WITH_TIME
        } else {
            CARD_HEIGHT
        };
        let unit = card_height + BETWEEN_CARDS;
        let column_width = CARD_WIDTH + BETWEEN_ROUNDS;
        let mut middles: Vec<Vec<f64>> = Vec::new();
        let mut lines = Vec::new();
        for (index, round) in stage.rounds.iter().enumerate() {
            let count = round.len();
            let Some(before) = index.checked_sub(1).map(|index| &middles[index]) else {
                middles.push((0..count).map(|at| at as f64 * unit + unit / 2.0).collect());
                continue;
            };
            let halves = count * 2 == before.len();
            let column: Vec<f64> = if halves {
                before
                    .chunks_exact(2)
                    .map(|pair| (pair[0] + pair[1]) / 2.0)
                    .collect()
            } else if count == before.len() {
                before.clone()
            } else {
                let height = before.iter().copied().fold(0.0, f64::max) + unit / 2.0;
                let step = height / count.max(1) as f64;
                (0..count).map(|at| at as f64 * step + step / 2.0).collect()
            };
            let from = (index - 1) as f64 * column_width + CARD_WIDTH;
            let to = index as f64 * column_width;
            let middle = (from + to) / 2.0;
            for (at, y) in column.iter().enumerate() {
                let feeders = if halves {
                    &before[at * 2..at * 2 + 2]
                } else if count == before.len() {
                    &before[at..=at]
                } else {
                    &[]
                };
                lines.extend(
                    feeders
                        .iter()
                        .map(|start| format!("M{from} {start}H{middle}V{y}H{to}")),
                );
            }
            middles.push(column);
        }
        let playing = stage.rounds.iter().position(|round| {
            round
                .iter()
                .any(|played| matches!(played.status, MatchStatus::Ready | MatchStatus::Waiting))
        });
        let shown = playing.unwrap_or(stage.rounds.len().saturating_sub(1));
        let height = middles.iter().flatten().copied().fold(0.0, f64::max) + unit / 2.0;
        let width = stage.rounds.len() as f64 * column_width - BETWEEN_ROUNDS;
        Tree {
            width: width.max(CARD_WIDTH),
            height,
            lines,
            rounds: stage
                .rounds
                .iter()
                .zip(&middles)
                .enumerate()
                .map(|(index, (round, middles))| TreeRound {
                    title: round_title(stage, index),
                    left: index as f64 * column_width,
                    is_shown: index == shown,
                    is_all_byes: round.iter().all(|played| played.status == MatchStatus::Bye),
                    spots: round
                        .iter()
                        .zip(middles)
                        .map(|(played, middle)| Spot {
                            top: middle - card_height / 2.0,
                            card: self.card(played, 0),
                        })
                        .collect(),
                })
                .collect(),
        }
    }
}

/// The ranks after which a ranking leads elsewhere. Several tables share a slice
/// rank by rank: no mark when it doesn't fall right, rather than a wrong one.
fn cuts(node: &Node, tables: i64) -> Vec<i64> {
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
