//! The sign of each kind of room, drawn by hand: no machine is sure to have a font with
//! those pictures.
mod encounters;
mod finds;
mod ways;

use guild_rpg::tower::choices::RoomKind;
use tiny_skia::Stroke;

use super::palettes::STONE;
use crate::drawing::{Canvas, Ink, Outline, round_pen};

/// A sign being drawn: its outlines are counted from its middle, half of it being 1.
struct Sign<'a> {
    canvas: &'a mut Canvas,
    x: f64,
    y: f64,
    half: f64,
    ink: Ink,
    pen: Stroke,
}

impl Sign<'_> {
    fn shape(&self) -> Outline {
        Outline::at(self.x, self.y, self.half)
    }

    /// A shape made of straight lines.
    fn polygon(&self, points: &[(f64, f64)]) -> Outline {
        let mut points = points.iter();
        let first = points.next().copied().unwrap_or_default();
        let start = self.shape().jump(first.0, first.1);
        let outline = points.fold(start, |outline, (x, y)| outline.line(*x, *y));
        outline.closed()
    }

    fn disc(&self, radius: f64) -> Outline {
        self.shape().disc(0.0, 0.0, radius)
    }

    fn draw(&mut self, outline: &Outline) {
        self.canvas.stroke(outline, &self.pen, self.ink);
    }

    fn fill(&mut self, outline: &Outline) {
        self.canvas.fill(outline, self.ink);
    }

    /// A line dug in what was filled, `width` being counted as the outlines are.
    fn carve(&mut self, outline: &Outline, width: f64) {
        let pen = round_pen((self.half * width).max(1.5));
        self.canvas.stroke(outline, &pen, STONE.floor);
    }
}

/// Draws the sign of `kind`, `size` wide, around this point.
pub fn sign(canvas: &mut Canvas, kind: RoomKind, (x, y): (f64, f64), size: f64, ink: Ink) {
    use RoomKind::*;
    let mut sign = Sign {
        canvas,
        x,
        y,
        half: size / 2.0,
        ink,
        pen: round_pen((size / 10.0).max(2.0)),
    };
    match kind {
        Start => sign.doorway(),
        Well => sign.well(),
        Entrance => sign.entrance(),
        Collapse => sign.broken_steps(),
        Toll => sign.coin(),
        Exit => sign.arrow_up(),
        Stairs => sign.steps(),
        Gate => sign.gate(),
        Seal => sign.seal(),
        WarpA => sign.portal("A"),
        WarpB => sign.portal("B"),
        Monster => sign.crossed_swords(),
        Elite => sign.skull(),
        Boss => sign.crown(),
        Trial => sign.hourglass(),
        Trap => sign.spikes(),
        Prisoner => sign.bars(),
        Mercenary => sign.soldier(),
        Mentor => sign.book(),
        Oracle => sign.eye(),
        Fountain => sign.water_drop(),
        Chest => sign.chest(),
        Campfire => sign.campfire(),
        Merchant => sign.purse(),
        Event => sign.question(),
        Shrine => sign.star(),
        Empty | Mimic | Ambush | Wanderer => {
            let dot = sign.disc(0.15);
            sign.fill(&dot);
        }
    }
}
