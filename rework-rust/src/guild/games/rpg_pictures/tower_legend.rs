//! What the signs of a floor mean: each room drawn as on the map, so that players know it
//! again there.
use guild_rpg::tower::choices::RoomKind;

use crate::{
    drawing::{Canvas, Side, dashed_pen, painted, pen, shortened},
    tower_look::{
        marks::{
            badge, check, fog, key, padlock, pawn, pennant, record_flag, strength, wanderer,
            warning,
        },
        masonry::{bricks, plate, sky},
        palettes::{FAINT_TEXT, GOLD, STONE, TEXT},
        rooms::{around, fire, held, square, tinted, trace},
    },
};

const COLUMNS: usize = 2;
const COLUMN: f64 = 330.0;
const ROW: f64 = 62.0;
const TILE: f64 = 46.0;
const MARGIN: f64 = 28.0;
const TOP: f64 = 76.0;

/// What is drawn over the rooms of the map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Marker {
    Pawn,
    Target,
    Cleared,
    Key,
    Badge,
    Power,
    Wanderer,
    Path,
    Pennant,
    Fog,
    Fire,
    Record,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    Room(RoomKind),
    /// A trapped room never met: under a lock.
    Locked(RoomKind),
    /// One already met: drawn as `looks_like`, with a warning.
    Trapped {
        room: RoomKind,
        looks_like: RoomKind,
    },
    Marker(Marker),
}

pub struct LegendEntry {
    pub label: String,
    pub sign: Sign,
}

/// What the signs of a map mean, two on a row.
pub struct LegendPicture {
    pub title: String,
    pub entries: Vec<LegendEntry>,
}

impl LegendPicture {
    /// The picture as PNG, `None` when it can't be drawn.
    pub async fn draw(self) -> Option<Vec<u8>> {
        painted("légende de la Tour", move || self.canvas()).await
    }

    fn canvas(&self) -> Option<Canvas> {
        let rows = self.entries.len().div_ceil(COLUMNS).max(1) as f64;
        let width = MARGIN * 2.0 + COLUMNS as f64 * COLUMN;
        let height = TOP + rows * ROW + MARGIN;
        let mut canvas = Canvas::new(width, height)?;
        sky(&mut canvas, (width, height), &STONE, None);
        let wall = (MARGIN - 10.0, TOP - 14.0);
        let size = (width - wall.0 * 2.0, rows * ROW + 20.0);
        bricks(&mut canvas, wall, size, STONE.dark_stone, 12.0);
        plate(
            &mut canvas,
            (width / 2.0, 36.0),
            &self.title,
            STONE.dark_stone,
        );

        for (place, entry) in self.entries.iter().enumerate() {
            let x = MARGIN + (place % COLUMNS) as f64 * COLUMN + 6.0;
            let y = TOP + (place / COLUMNS) as f64 * ROW + (ROW - TILE) / 2.0;
            entry.sign.draw(&mut canvas, (x, y));
            let label = shortened(&entry.label, 17.0, COLUMN - TILE - 30.0);
            let is_locked = matches!(entry.sign, Sign::Locked(_));
            let ink = if is_locked { FAINT_TEXT } else { TEXT };
            let start = (x + TILE + 14.0, y + TILE / 2.0);
            canvas.write(&label, start, 17.0, ink, Side::Left);
        }
        Some(canvas)
    }
}

impl Sign {
    /// Draws its square, the corner of which is here.
    fn draw(self, canvas: &mut Canvas, corner: (f64, f64)) {
        let floor = square(corner, TILE, 7.0);
        let middle = middle_of(corner);
        canvas.fill(&floor, STONE.floor);
        match self {
            Self::Marker(marker) => {
                canvas.stroke(&floor, &pen(2.0), STONE.corridor);
                marker.draw(canvas, corner);
            }
            Self::Locked(_) => {
                fog(canvas, corner, TILE, 5);
                canvas.stroke(&floor, &pen(2.0), STONE.corridor);
                padlock(canvas, middle, TILE * 0.6);
            }
            Self::Room(shown)
            | Self::Trapped {
                looks_like: shown, ..
            } => {
                tinted(canvas, &floor, shown, 2.0, false);
                held(canvas, shown, middle, TILE, 0.3);
                if matches!(self, Self::Trapped { .. }) {
                    let place = (corner.0 + TILE - 3.0, corner.1 + 3.0);
                    warning(canvas, place, TILE * 0.17);
                }
            }
        }
    }
}

const fn middle_of((x, y): (f64, f64)) -> (f64, f64) {
    (x + TILE / 2.0, y + TILE / 2.0)
}

impl Marker {
    fn draw(self, canvas: &mut Canvas, corner: (f64, f64)) {
        let middle = middle_of(corner);
        // A place of the square, counted from its corner.
        let at = |x: f64, y: f64| (corner.0 + x, corner.1 + y);
        match self {
            Self::Pawn => pawn(canvas, middle, TILE * 0.55),
            Self::Target => {
                let edge = around(corner, TILE, 2.0, 9.0);
                canvas.stroke(&edge, &dashed_pen(2.0, 5.0, 4.0), TEXT);
            }
            Self::Cleared => {
                trace(canvas, RoomKind::Monster, middle, TILE * 0.55);
                check(canvas, at(TILE * 0.8, TILE * 0.8), TILE * 0.26);
            }
            Self::Key => key(canvas, at(6.0, TILE - 6.0), TILE * 0.4),
            Self::Badge => badge(canvas, middle, TILE * 0.2, 1),
            Self::Power => strength(canvas, at(TILE - 4.0, TILE - 4.0), 12.0, 150),
            Self::Wanderer => wanderer(canvas, middle, TILE * 0.22),
            Self::Path => {
                let edge = around(corner, TILE, 1.0, 8.0);
                canvas.stroke(&edge, &pen(3.0), GOLD);
            }
            Self::Pennant => pennant(canvas, at(TILE * 0.3, TILE * 0.2), TILE * 0.6),
            Self::Fog => fog(canvas, corner, TILE, 3),
            Self::Fire => fire(canvas, corner, TILE),
            Self::Record => record_flag(canvas, at(TILE * 0.45, TILE / 2.0), TILE * 0.3),
        }
    }
}
