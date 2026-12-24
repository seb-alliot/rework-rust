//! The board of a tournament: its groups, its trees and its finals laid out in
//! one drawing. Every colour is written in it: the image exported from the
//! page is the drawing itself, which reads no style sheet.
mod sections;
mod shapes;

use runique::prelude::*;

use super::answer::{Stage, Tournament};
use shapes::{Drawn, PLAIN, ROW, Shape, Written, filled, fit_in_box};

const BACKGROUND: &str = "#1c1d21";

const HEADER: &str = "#2a2b30";

const HEADER_TEXT: &str = "#d4d4d8";

const TEXT: &str = "#f4f4f5";

const MUTED: &str = "#a1a1aa";

const ACCENT: &str = "#f0803c";

const LIVE: &str = "#ef4444";

const CHAMPION: &str = "#facc15";

const WHITE: &str = "#ffffff";

const MATCH_HEIGHT: f64 = ROW * 2.0 + 1.0;

const BOX_WIDTH: f64 = 210.0;

const EDGE: f64 = 24.0;

const SECTION_GAP: f64 = 36.0;

const TITLE_HEIGHT: f64 = 26.0;

const NARROWEST: f64 = 560.0;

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
            let name = format!("🏆 {}", fit_in_box(&champion.name, 28));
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
}
