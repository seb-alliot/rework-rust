//! The groups and the trees, laid out.
use super::{
    ACCENT, BOX_WIDTH, Board, EDGE, HEADER, HEADER_TEXT, MATCH_HEIGHT, MUTED, TEXT, TITLE_HEIGHT,
    WHITE,
    shapes::{
        Drawn, LINE_OF_MATCH, PLAIN, ROW, SEED, SEED_WIDTH, Shape, Written, filled, fit_in_box,
    },
};
use crate::answer::Stage;
use pages_core::dashboard::shared::writing::translated_texts::{text, text_with};

const COLUMN_GAP: f64 = 56.0;

const ROW_GAP: f64 = 18.0;

const HEAD_HEIGHT: f64 = 30.0;

const GROUP_WIDTH: f64 = 330.0;

const GROUPS_BY_ROW: usize = 3;

/// What a part of the board takes, with its drawing.
pub(super) struct Section {
    pub(super) width: f64,
    pub(super) height: f64,
}

impl Board {
    pub(super) fn title(&mut self, top: f64, title: String) {
        let written = Written {
            fill: MUTED,
            size: "13",
            weight: "600",
            ..PLAIN
        };
        self.shapes.push(written.at(EDGE, top + 16.0, title));
    }

    /// The tables of the groups, three by row.
    pub(super) fn groups(&mut self, stages: &[&Stage], top: f64, qualified: i64) -> Section {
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
                    fit_in_box(&row.entrant.name, 22),
                ),
                column(TEXT, "12.5").at(wins, line + 16.0, row.wins.to_string()),
                column(TEXT, "12.5").at(losses, line + 16.0, row.losses.to_string()),
                column(MUTED, "12").at(sets, line + 16.0, format!("{sign}{difference}")),
            ]);
        }
    }

    /// A tree: a column by round, each match between the two that feed it.
    pub(super) fn tree(&mut self, stage: &Stage, top: f64, is_double: bool) -> Section {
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
