//! The ladder beside the map: the floors to come above, the one of the player lit, those
//! passed below.
use super::{FloorPicture, Rung, RungPlace};
use crate::{
    drawing::{Canvas, Ink, Outline, Side, pen, shortened},
    tower_look::{
        marks::{arrow_up, check, pawn, record_flag},
        palettes::{FAINT_TEXT, GOLD, TEXT, VIOLET, palette_of, theme_at},
    },
};

pub const WIDTH: f64 = 250.0;
/// How far under a card the next one starts.
const GAP: f64 = 12.0;
/// Where the marks are, from the left of a card.
const MARKS: f64 = 22.0;

impl FloorPicture {
    /// Draws the ladder in the middle of a column that starts here.
    pub(super) fn steps(&self, canvas: &mut Canvas, (x, y): (f64, f64), height: f64) {
        if self.ladder.is_empty() {
            return;
        }
        let count = self.ladder.len() as f64;
        let pitch = ((height - 20.0) / count).min(64.0);
        let top = y + (height - pitch * count) / 2.0;
        let bottom = top + pitch * count;

        // The thread of the climb goes behind the cards.
        let thread = Outline::from(x + MARKS, top).line(x + MARKS, bottom - GAP);
        canvas.stroke(&thread, &pen(3.0), FAINT_TEXT.faded(0.35));
        let mut card_top = top;
        for rung in &self.ladder {
            rung.draw(canvas, (x, card_top), pitch - GAP);
            card_top += pitch;
        }
        if let Some(record) = &self.record {
            let under = bottom + 6.0;
            record_flag(canvas, (x + 12.0, under), 9.0);
            let label = shortened(record, 14.0, WIDTH - 30.0);
            canvas.write(&label, (x + 28.0, under), 14.0, GOLD, Side::Left);
        }
    }
}

impl Rung {
    fn draw(&self, canvas: &mut Canvas, (x, y): (f64, f64), height: f64) {
        let is_here = self.place == RungPlace::Here;
        let card = Outline::rounded(x, y, WIDTH, height, 10.0);
        let white = Ink::of(0xffffff);
        let background = if is_here {
            VIOLET.faded(0.28)
        } else {
            white.faded(0.05)
        };
        canvas.fill(&card, background);
        // The floors passed make a band of colours, each its own.
        let tint = palette_of(theme_at(self.theme, self.floor)).banner;
        let (light, strong) = if self.place == RungPlace::Above {
            (0.08, 0.35)
        } else {
            (0.18, 0.9)
        };
        canvas.fill(&card, tint.faded(light));
        let edge = Outline::at(x, y, 1.0).rectangle((WIDTH - 7.0, 0.0), (7.0, height));
        canvas.fill_within(&card, &edge, tint.faded(strong));

        let (line, border) = if is_here {
            (2.5, VIOLET)
        } else {
            (1.0, Ink::of(0xc4a8ff).faded(0.18))
        };
        canvas.stroke(&card, &pen(line), border);

        let middle = y + height / 2.0;
        let mark = (x + MARKS, middle);
        let (size, ink) = match self.place {
            RungPlace::Below => {
                check(canvas, mark, 16.0);
                (15.0, FAINT_TEXT)
            }
            RungPlace::Here => {
                pawn(canvas, mark, 16.0);
                (17.0, TEXT)
            }
            RungPlace::Above => {
                arrow_up(canvas, (mark.0, middle + 6.0), 9.0);
                (15.0, TEXT.faded(0.6))
            }
        };
        let taken = if self.is_record { 78.0 } else { 52.0 };
        let label = shortened(&self.label, size, WIDTH - taken);
        canvas.write(&label, (x + 44.0, middle), size, ink, Side::Left);
        if self.is_record {
            record_flag(canvas, (x + WIDTH - 30.0, middle), 11.0);
        }
    }
}
