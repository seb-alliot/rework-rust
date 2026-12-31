//! The parts of a card: its panels, its numbers, its slots and its gauges.
use base_writing::format::filled;
use runique::translation::Lang;

use super::{
    CardGauge, CardItem, CardSlot, EDGE, FAINT, FAINTER, HEIGHT, RIGHT, RIGHT_WIDTH, TEXT, VIOLET,
    said,
};
use crate::drawing::{Canvas, Ink, Outline, Side, pen, straight_shade, width_of};

const WHITE: Ink = Ink::of(0xffffff);
const PANEL: Ink = WHITE.faded(0.05);
const BORDER: Ink = Ink::of(0xc4a8ff).faded(0.22);

const SLOT_HEIGHT: f64 = 34.0;
pub const GAUGE_HEIGHT: f64 = 16.0;

/// `text` cut until it fits in `widest`, with an ellipsis at its end.
pub fn fitted(text: &str, size: f64, widest: f64) -> String {
    if width_of(text, size) <= widest {
        return text.to_string();
    }
    let mut cut = format!("{text}…");
    while cut.chars().count() > 2 && width_of(&cut, size) > widest {
        // The ellipsis, and the last letter before it.
        cut.pop();
        cut.pop();
        cut.push('…');
    }
    cut
}

fn framed(canvas: &mut Canvas, outline: &Outline, background: Ink) {
    canvas.fill(outline, background);
    canvas.stroke(outline, &pen(1.4), BORDER);
}

/// One of the two panels, as high as the card.
pub fn panel(canvas: &mut Canvas, x: f64, width: f64) {
    let panel = Outline::softened(x, EDGE, width, HEIGHT - EDGE * 2.0, 16.0);
    framed(canvas, &panel, PANEL);
}

/// What announces a part of the right panel.
pub fn caption(canvas: &mut Canvas, text: &str, y: f64) {
    canvas.write_above(text, (RIGHT, y), 13.0, VIOLET, Side::Left);
}

/// A number of the fights, and its name under it.
pub fn tile(canvas: &mut Canvas, (x, y): (f64, f64), width: f64, number: &str, name: &str) {
    const TILE_HEIGHT: f64 = 56.0;
    let tile = Outline::softened(x, y, width, TILE_HEIGHT, 10.0);
    framed(canvas, &tile, WHITE.faded(0.03));
    let middle = x + width / 2.0;
    let number_at = (middle, y + TILE_HEIGHT / 2.0 + 4.0);
    canvas.write_above(number, number_at, 22.0, TEXT, Side::Center);
    let name_at = (middle, y + TILE_HEIGHT - 9.0);
    canvas.write_above(name, name_at, 11.0, FAINTER, Side::Center);
}

fn color_of(rarity: &str) -> Ink {
    match rarity {
        "COMMON" => Ink::of(0x9aa0a6),
        "UNCOMMON" => Ink::of(0x4ade80),
        "RARE" => Ink::of(0x60a5fa),
        "EPIC" => Ink::of(0xc084fc),
        "LEGENDARY" => Ink::of(0xfbbf24),
        _ => TEXT,
    }
}

impl CardItem {
    fn shown_name(&self) -> String {
        if self.upgrade > 0 {
            format!("{} +{}", self.name, self.upgrade)
        } else {
            self.name.clone()
        }
    }
}

impl CardSlot {
    pub(super) fn draw(&self, canvas: &mut Canvas, y: f64, lang: Lang) {
        let is_locked = self.locked_until.is_some();
        let row = Outline::softened(RIGHT, y, RIGHT_WIDTH, SLOT_HEIGHT, 8.0);
        let background = if is_locked {
            Ink::of(0x000000).faded(0.18)
        } else {
            PANEL
        };
        framed(canvas, &row, background);

        let middle = y + SLOT_HEIGHT / 2.0;
        let label = fitted(&self.label, 12.0, 110.0);
        let ink = if is_locked { FAINTER } else { FAINT };
        canvas.write(&label, (RIGHT + 12.0, middle), 12.0, ink, Side::Left);

        let (text, size, ink) = match (self.locked_until, &self.item) {
            (Some(level), _) => {
                let locked = said(lang, "slot_locked");
                (filled(locked, "level", &level.to_string()), 13.0, FAINTER)
            }
            (None, Some(item)) => (item.shown_name(), 14.0, color_of(&item.rarity)),
            (None, None) => ("—".to_string(), 13.0, FAINTER),
        };
        let text = fitted(&text, size, RIGHT_WIDTH - 144.0);
        canvas.write(&text, (RIGHT + 132.0, middle), size, ink, Side::Left);
    }
}

impl CardGauge {
    pub(super) fn draw(&self, canvas: &mut Canvas, y: f64, name: &str, ink: Ink) {
        let line = y - 6.0;
        canvas.write_above(name, (RIGHT, line), 13.0, FAINT, Side::Left);
        let end = (RIGHT + RIGHT_WIDTH, line);
        canvas.write_above(&self.shown, end, 13.0, TEXT, Side::Right);

        let bar = |width: f64| Outline::softened(RIGHT, y, width, GAUGE_HEIGHT, GAUGE_HEIGHT / 2.0);
        canvas.fill(&bar(RIGHT_WIDTH), WHITE.faded(0.1));
        // A character may have a gauge that holds nothing.
        if self.most <= 0 || self.current <= 0 {
            return;
        }
        let share = (self.current as f64 / self.most as f64).min(1.0);
        let width = RIGHT_WIDTH * share;
        let inks = [(0.0, ink), (1.0, ink.faded(2.0 / 3.0))];
        let shade = straight_shade((RIGHT, y), (RIGHT + width, y), &inks);
        canvas.fill(&bar(width.max(GAUGE_HEIGHT)), shade);
    }
}
