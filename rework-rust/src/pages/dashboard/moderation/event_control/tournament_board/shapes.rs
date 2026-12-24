//! The shapes of the drawing: boxes, lines and texts.
use runique::prelude::*;

use super::{ACCENT, BOX_WIDTH, LIVE, MATCH_HEIGHT, MUTED, TEXT, WHITE};
use crate::answer::{Entrant, Match};
use pages_core::dashboard::shared::writing::translated_texts::text_with;

pub(super) const LINE_OF_MATCH: &str = "#3a3b41";

pub(super) const SEED: &str = "#4b4c53";

pub(super) const ROW: f64 = 24.0;

pub(super) const SEED_WIDTH: f64 = 24.0;

const SCORE_WIDTH: f64 = 30.0;

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub(super) enum Shape {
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
pub(super) struct Drawn {
    /// Its place in the address of its dialog; `None` when its score can't be given.
    pub(super) scored: Option<String>,
    label: String,
    is_faded: bool,
    pub(super) shapes: Vec<Shape>,
}

pub(super) fn filled(x: f64, y: f64, width: f64, height: f64, fill: &'static str) -> Shape {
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
pub(super) struct Written {
    pub(super) fill: &'static str,
    pub(super) size: &'static str,
    pub(super) weight: &'static str,
    pub(super) anchor: &'static str,
}

pub(super) const PLAIN: Written = Written {
    fill: TEXT,
    size: "12.5",
    weight: "400",
    anchor: "start",
};

impl Written {
    pub(super) fn at(self, x: f64, y: f64, text: impl Into<String>) -> Shape {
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
pub(super) fn fit_in_box(name: &str, most: usize) -> String {
    if name.chars().count() <= most {
        return name.to_string();
    }
    let kept: String = name.chars().take(most - 1).collect();
    format!("{kept}…")
}

impl Drawn {
    pub(super) fn of(played: &Match, x: f64, y: f64) -> Self {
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
        draw_match_side(&mut shapes, played, 1, x, y);
        draw_match_side(&mut shapes, played, 2, x, y + ROW + 1.0);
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
        Self {
            scored: played
                .is_ready()
                .then(|| format!("{}/{}/{}", played.stage, played.round, played.position)),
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
fn draw_match_side(shapes: &mut Vec<Shape>, played: &Match, side: i64, x: f64, y: f64) {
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
        Some(entrant) => fit_in_box(&entrant.name, 21),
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
