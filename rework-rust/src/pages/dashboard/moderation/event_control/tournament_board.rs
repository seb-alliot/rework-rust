//! The board of a tournament: its groups, its trees and its finals laid out in
//! one drawing. Every colour is written in it: the image exported from the
//! page is the drawing itself, which reads no style sheet.
use runique::prelude::serde_json::json;
use runique::prelude::*;

use super::answer::{Entrant, Match, Stage, Tournament};
use crate::pages::dashboard::shared::translated_texts::{text, text_with};

const BACKGROUND: &str = "#1c1d21";
const HEADER: &str = "#2a2b30";
const HEADER_TEXT: &str = "#d4d4d8";
const LINE_OF_MATCH: &str = "#3a3b41";
const SEED: &str = "#4b4c53";
const TEXT: &str = "#f4f4f5";
const MUTED: &str = "#a1a1aa";
const ACCENT: &str = "#f0803c";
const LIVE: &str = "#ef4444";
const CHAMPION: &str = "#facc15";
const WHITE: &str = "#ffffff";

const ROW: f64 = 24.0;
const MATCH_HEIGHT: f64 = ROW * 2.0 + 1.0;
const BOX_WIDTH: f64 = 210.0;
const SEED_WIDTH: f64 = 24.0;
const SCORE_WIDTH: f64 = 30.0;
const COLUMN_GAP: f64 = 56.0;
const ROW_GAP: f64 = 18.0;
const HEAD_HEIGHT: f64 = 30.0;
const EDGE: f64 = 24.0;
const SECTION_GAP: f64 = 36.0;
const TITLE_HEIGHT: f64 = 26.0;
const GROUP_WIDTH: f64 = 330.0;
const NARROWEST: f64 = 560.0;
const GROUPS_BY_ROW: usize = 3;

/// As `bracket_board` of `components/events/tournament_board.html` draws it.
#[derive(Serialize)]
pub struct Board {
    width: f64,
    height: f64,
    label: String,
    /// What is drawn under the matches.
    shapes: Vec<Shape>,
    matches: Vec<Drawn>,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum Shape {
    Rect {
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        fill: &'static str,
        /// A frame instead of a filled box.
        is_frame: bool,
    },
    Text {
        x: f64,
        y: f64,
        fill: &'static str,
        size: &'static str,
        weight: &'static str,
        anchor: &'static str,
        text: String,
    },
    Line {
        d: String,
    },
    Dot {
        x: f64,
        y: f64,
        fill: &'static str,
    },
}

/// A match of a tree.
#[derive(Serialize)]
struct Drawn {
    /// What its dialog needs, in JSON; `None` when its score can't be given.
    scored: Option<String>,
    label: String,
    is_faded: bool,
    shapes: Vec<Shape>,
}

fn filled(x: f64, y: f64, width: f64, height: f64, fill: &'static str) -> Shape {
    Shape::Rect {
        x,
        y,
        width,
        height,
        fill,
        is_frame: false,
    }
}

#[derive(Clone, Copy)]
struct Written {
    fill: &'static str,
    size: &'static str,
    weight: &'static str,
    anchor: &'static str,
}

const PLAIN: Written = Written {
    fill: TEXT,
    size: "12.5",
    weight: "400",
    anchor: "start",
};

impl Written {
    fn at(self, x: f64, y: f64, text: impl Into<String>) -> Shape {
        Shape::Text {
            x,
            y,
            fill: self.fill,
            size: self.size,
            weight: self.weight,
            anchor: self.anchor,
            text: text.into(),
        }
    }
}

/// A name cut to what its box holds.
fn fit(name: &str, most: usize) -> String {
    if name.chars().count() <= most {
        return name.to_string();
    }
    let kept: String = name.chars().take(most - 1).collect();
    format!("{kept}…")
}

/// What a part of the board takes, with its drawing.
struct Section {
    width: f64,
    height: f64,
}

impl Board {
    pub fn of(tournament: &Tournament) -> Self {
        let mut board = Self {
            width: 0.0,
            height: 0.0,
            label: tournament.event.title.clone(),
            shapes: Vec::new(),
            matches: Vec::new(),
        };
        let mut top = EDGE + 34.0;
        let mut widest = NARROWEST;
        let groups: Vec<&Stage> = tournament
            .stages
            .iter()
            .filter(|stage| stage.kind == "group")
            .collect();
        if !groups.is_empty() {
            let section = board.groups(&groups, top, tournament.settings.group_qualifiers);
            widest = widest.max(section.width);
            top += section.height + SECTION_GAP;
        }
        let is_double = tournament.settings.format == "DOUBLE";
        for stage in &tournament.stages {
            if stage.kind != "bracket" || stage.rounds.is_empty() {
                continue;
            }
            let section = board.tree(stage, top, is_double);
            widest = widest.max(section.width);
            top += section.height + SECTION_GAP;
        }
        board.width = widest;
        board.height = top - SECTION_GAP + EDGE;
        board.head(tournament);
        board
    }

    /// The same for who only follows it: no score to give.
    pub fn to_follow(tournament: &Tournament) -> Self {
        let mut board = Self::of(tournament);
        for played in &mut board.matches {
            played.scored = None;
        }
        board
    }

    /// The title, with who won or that it is being played.
    fn head(&mut self, tournament: &Tournament) {
        let right = self.width - EDGE;
        let title = Written {
            size: "18",
            weight: "700",
            ..PLAIN
        };
        let state = Written {
            size: "13",
            weight: "700",
            anchor: "end",
            ..PLAIN
        };
        let mut shapes = vec![
            filled(0.0, 0.0, self.width, self.height, BACKGROUND),
            title.at(EDGE, EDGE + 14.0, tournament.event.title.as_str()),
        ];
        if tournament.event.status == "ONGOING" {
            shapes.push(Shape::Dot {
                x: right - 52.0,
                y: EDGE + 8.0,
                fill: LIVE,
            });
            shapes.push(state.at(right, EDGE + 13.0, "LIVE"));
        } else if let Some(champion) = &tournament.champion {
            let name = format!("🏆 {}", fit(&champion.name, 28));
            let gold = Written {
                fill: CHAMPION,
                ..state
            };
            shapes.push(gold.at(right, EDGE + 13.0, name));
        }
        // Under everything else.
        shapes.append(&mut self.shapes);
        self.shapes = shapes;
    }

    fn title(&mut self, top: f64, title: String) {
        let written = Written {
            fill: MUTED,
            size: "13",
            weight: "600",
            ..PLAIN
        };
        self.shapes.push(written.at(EDGE, top + 16.0, title));
    }

    /// The tables of the groups, three by row.
    fn groups(&mut self, stages: &[&Stage], top: f64, qualified: i64) -> Section {
        self.title(top, text("tn_stage_groups"));
        let by_row = stages.len().min(GROUPS_BY_ROW);
        let mut row_top = top + TITLE_HEIGHT;
        let mut height = TITLE_HEIGHT;
        for row in stages.chunks(by_row) {
            let tallest = row.iter().map(|stage| stage.table.len()).max().unwrap_or(0);
            let row_height = HEAD_HEIGHT + tallest as f64 * ROW + 8.0;
            for (place, stage) in row.iter().enumerate() {
                let x = EDGE + place as f64 * (GROUP_WIDTH + COLUMN_GAP / 2.0);
                self.group(stage, x, row_top, qualified);
            }
            row_top += row_height + ROW_GAP;
            height += row_height + ROW_GAP;
        }
        Section {
            width: EDGE * 2.0
                + by_row as f64 * GROUP_WIDTH
                + (by_row as f64 - 1.0) * (COLUMN_GAP / 2.0),
            height,
        }
    }

    fn group(&mut self, stage: &Stage, x: f64, y: f64, qualified: i64) {
        // `G0` is the group A.
        let letter = stage
            .id
            .get(1..)
            .and_then(|number| number.parse::<u8>().ok())
            .filter(|number| *number < 26)
            .map_or_else(
                || stage.id.clone(),
                |number| char::from(b'A' + number).to_string(),
            );
        let head = Written {
            fill: HEADER_TEXT,
            weight: "600",
            ..PLAIN
        };
        let column = |fill, size| Written {
            fill,
            size,
            anchor: "middle",
            ..PLAIN
        };
        let wins = x + GROUP_WIDTH - 110.0;
        let losses = x + GROUP_WIDTH - 75.0;
        let sets = x + GROUP_WIDTH - 30.0;
        self.shapes.extend([
            filled(x, y, GROUP_WIDTH, HEAD_HEIGHT - 4.0, HEADER),
            head.at(
                x + 10.0,
                y + 17.0,
                text_with("tn_group_name", &[("name", &letter)]),
            ),
            column(MUTED, "11").at(wins, y + 17.0, text("tn_col_wins_short")),
            column(MUTED, "11").at(losses, y + 17.0, text("tn_col_losses_short")),
            column(MUTED, "11").at(sets, y + 17.0, text("tn_col_sets_short")),
        ]);
        for (place, row) in stage.table.iter().enumerate() {
            let line = y + HEAD_HEIGHT + place as f64 * ROW;
            let goes_on = qualified > 0 && row.rank <= qualified;
            let (rank_box, rank_text) = if goes_on {
                (ACCENT, WHITE)
            } else {
                (SEED, MUTED)
            };
            let difference = row.sets_won - row.sets_lost;
            let sign = if difference > 0 { "+" } else { "" };
            self.shapes.extend([
                filled(x, line, GROUP_WIDTH, ROW - 1.0, LINE_OF_MATCH),
                filled(x, line, SEED_WIDTH, ROW - 1.0, rank_box),
                column(rank_text, "11").at(x + SEED_WIDTH / 2.0, line + 16.0, row.rank.to_string()),
                PLAIN.at(
                    x + SEED_WIDTH + 8.0,
                    line + 16.0,
                    fit(&row.entrant.name, 22),
                ),
                column(TEXT, "12.5").at(wins, line + 16.0, row.wins.to_string()),
                column(TEXT, "12.5").at(losses, line + 16.0, row.losses.to_string()),
                column(MUTED, "12").at(sets, line + 16.0, format!("{sign}{difference}")),
            ]);
        }
    }

    /// A tree: a column by round, each match between the two that feed it.
    fn tree(&mut self, stage: &Stage, top: f64, is_double: bool) -> Section {
        self.title(top, stage_title(&stage.id, is_double));
        let rounds = stage.rounds.len();
        let first = stage.rounds[0].len().max(1);
        let body_top = top + TITLE_HEIGHT + HEAD_HEIGHT + 10.0;
        let body_height = first as f64 * (MATCH_HEIGHT + ROW_GAP);
        let column_of = |round: usize| EDGE + round as f64 * (BOX_WIDTH + COLUMN_GAP);
        let middle_of = |round: usize, place: usize| {
            body_top + (place as f64 + 0.5) * (body_height / stage.rounds[round].len() as f64)
        };
        let head = Written {
            fill: HEADER_TEXT,
            size: "12",
            anchor: "middle",
            ..PLAIN
        };

        for round in 0..rounds {
            let x = column_of(round);
            let label = round_label(&stage.id, round, rounds, is_double);
            self.shapes.extend([
                filled(x, top + TITLE_HEIGHT, BOX_WIDTH, HEAD_HEIGHT - 6.0, HEADER),
                head.at(x + BOX_WIDTH / 2.0, top + TITLE_HEIGHT + 16.0, label),
            ]);
        }
        for (round, matches) in stage.rounds.iter().enumerate() {
            let x = column_of(round);
            for (place, played) in matches.iter().enumerate() {
                let middle = middle_of(round, place);
                if let Some(next) = stage.rounds.get(round + 1).filter(|next| !next.is_empty()) {
                    // As many matches in the next round, in the losers' tree:
                    // a straight line.
                    let fed = if next.len() == matches.len() {
                        place
                    } else {
                        place / 2
                    };
                    let fed = fed.min(next.len() - 1);
                    let from = x + BOX_WIDTH;
                    let turn = from + COLUMN_GAP / 2.0;
                    let end = from + COLUMN_GAP;
                    let to = middle_of(round + 1, fed);
                    self.shapes.push(Shape::Line {
                        d: format!("M{from} {middle}H{turn}V{to}H{end}"),
                    });
                }
                let has_someone = played.player1.is_some() || played.player2.is_some();
                if has_someone || played.status != "bye" {
                    self.matches
                        .push(Drawn::of(played, x, middle - MATCH_HEIGHT / 2.0));
                }
            }
        }
        Section {
            width: EDGE * 2.0 + rounds as f64 * BOX_WIDTH + (rounds as f64 - 1.0) * COLUMN_GAP,
            height: TITLE_HEIGHT + HEAD_HEIGHT + 10.0 + body_height,
        }
    }
}

fn stage_title(stage: &str, is_double: bool) -> String {
    text(match stage {
        "W" if is_double => "tn_stage_winners",
        "W" => "tn_stage_bracket",
        "L" => "tn_stage_losers",
        "GF" => "tn_stage_grand_final",
        "P3" => "tn_stage_third_place",
        "PO" => "tn_stage_playoffs",
        _ => "tn_stage_groups",
    })
}

fn round_label(stage: &str, round: usize, rounds: usize, is_double: bool) -> String {
    let numbered = || text_with("tn_round_n", &[("n", &(round + 1).to_string())]);
    if stage == "L" {
        return numbered();
    }
    match rounds - 1 - round {
        0 if is_double => text("tn_round_winners_final"),
        0 => text("tn_round_final"),
        1 => text("tn_round_semis"),
        2 => text("tn_round_quarters"),
        _ => numbered(),
    }
}

impl Drawn {
    fn of(played: &Match, x: f64, y: f64) -> Self {
        let number = Written {
            fill: MUTED,
            size: "10.5",
            anchor: "end",
            ..PLAIN
        };
        let mut shapes = vec![number.at(
            x - 6.0,
            y + MATCH_HEIGHT / 2.0 + 4.0,
            played.number.to_string(),
        )];
        side(&mut shapes, played, 1, x, y);
        side(&mut shapes, played, 2, x, y + ROW + 1.0);
        if played.status == "live" {
            shapes.push(Shape::Rect {
                x,
                y,
                width: BOX_WIDTH,
                height: MATCH_HEIGHT,
                fill: LIVE,
                is_frame: true,
            });
        }
        let name = |player: &Option<Entrant>| {
            player
                .as_ref()
                .map_or_else(String::new, |entrant| entrant.name.clone())
        };
        let (first, second) = (name(&played.player1), name(&played.player2));
        let number = played.number.to_string();
        let is_ready = played.player1.is_some()
            && played.player2.is_some()
            && !matches!(played.status.as_str(), "waiting" | "bye");
        Self {
            scored: is_ready.then(|| {
                json!({
                    "stage": played.stage,
                    "round": played.round,
                    "position": played.position,
                    "number": played.number,
                    "bestOf": played.best_of,
                    "first": first,
                    "second": second,
                    "score1": played.score1,
                    "score2": played.score2,
                    "sets": played.sets,
                    "isPlayed": played.is_played(),
                })
                .to_string()
            }),
            label: text_with(
                "tn_match_aria",
                &[("number", &number), ("a", &first), ("b", &second)],
            ),
            is_faded: played.status == "bye",
            shapes,
        }
    }
}

/// One of the two lines of a match: the seed, the name and the score.
fn side(shapes: &mut Vec<Shape>, played: &Match, side: i64, x: f64, y: f64) {
    let (entrant, score) = if side == 1 {
        (&played.player1, played.score1)
    } else {
        (&played.player2, played.score2)
    };
    let has_won = played.winner == Some(side);
    let middle = |fill, size, weight| Written {
        fill,
        size,
        weight,
        anchor: "middle",
    };
    shapes.push(filled(x, y, BOX_WIDTH, ROW, LINE_OF_MATCH));
    shapes.push(filled(x, y, SEED_WIDTH, ROW, SEED));
    if let Some(entrant) = entrant {
        let seed = middle(MUTED, "11", "400");
        shapes.push(seed.at(x + SEED_WIDTH / 2.0, y + 16.0, entrant.seed.to_string()));
    }
    let name = match entrant {
        Some(entrant) => fit(&entrant.name, 21),
        None if played.status == "bye" => "—".to_string(),
        None => String::new(),
    };
    let written = Written {
        fill: if entrant.is_some() { TEXT } else { MUTED },
        weight: if has_won { "600" } else { "400" },
        ..PLAIN
    };
    shapes.push(written.at(x + SEED_WIDTH + 8.0, y + 16.0, name));
    let score_box = if has_won { ACCENT } else { SEED };
    shapes.push(filled(
        x + BOX_WIDTH - SCORE_WIDTH,
        y,
        SCORE_WIDTH,
        ROW,
        score_box,
    ));
    if played.is_played() && entrant.is_some() {
        let shown = middle(if has_won { WHITE } else { TEXT }, "12.5", "600");
        shapes.push(shown.at(
            x + BOX_WIDTH - SCORE_WIDTH / 2.0,
            y + 16.0,
            score.to_string(),
        ));
    }
}
