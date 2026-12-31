//! The Tower from the front, with the floors just under and just above one of them.
use guild_rpg::tower::choices::{RoomKind, Theme};

use crate::{
    drawing::{Canvas, Ink, Outline, Side, painted, pen, shortened, straight_shade},
    tower_look::{
        marks::{arrow_up, check, pawn},
        masonry::{bricks, plate, sky},
        palettes::{FAINT_TEXT, GOLD, LIT_WINDOW, Palette, TEXT, color_of, palette_of, theme_at},
        signs::sign,
    },
};

/// How many floors are shown on each side.
const BELOW: i32 = 2;
const ABOVE: i32 = 3;
/// How high a floor is, and how wide the Tower and its walls are.
const FLOOR: f64 = 58.0;
const WIDTH: f64 = 520.0;
const WALLS: f64 = 340.0;
const LEFT: f64 = (WIDTH - WALLS) / 2.0;
const RIGHT: f64 = LEFT + WALLS;
const MIDDLE: f64 = WIDTH / 2.0;
const TOP: f64 = 40.0;
const PANEL: f64 = 300.0;
/// How many lines a panel has room for.
const MOST_LINES: usize = 9;

/// A few short lines beside the Tower.
pub struct TowerPanel {
    pub title: String,
    pub lines: Vec<String>,
}

/// The Tower seen from the front, one floor lit.
pub struct ShaftPicture {
    pub title: String,
    pub floor: i32,
    /// A guardian every so many floors, 0 to show none.
    pub boss_every: i32,
    /// The names of the floors shown, from the highest (`floor + 3`) to the lowest
    /// (`floor - 2`); empty under the first one, which isn't drawn.
    pub labels: Vec<String>,
    pub panel: Option<TowerPanel>,
}

impl ShaftPicture {
    /// The picture as PNG, `None` when it can't be drawn.
    pub async fn draw(self) -> Option<Vec<u8>> {
        painted("puits de la Tour", move || self.canvas()).await
    }

    fn canvas(&self) -> Option<Canvas> {
        let palette = palette_of(theme_at(Theme::Auto, self.floor));
        let walls = f64::from(ABOVE + 1 + BELOW) * FLOOR;
        let foot = TOP + walls;
        let panel = self.panel.as_ref();
        let width = WIDTH + panel.map_or(0.0, |_| PANEL + 20.0);
        let height = foot + 90.0;

        let mut canvas = Canvas::new(width, height)?;
        let moon = Some((WIDTH - 46.0, 30.0));
        sky(&mut canvas, (width, height), palette, moon);
        bricks(
            &mut canvas,
            (LEFT, TOP),
            (WALLS, walls),
            palette.stone,
            14.0,
        );
        let mut labels = self.labels.iter();
        for row in 0..=ABOVE + BELOW {
            let y = TOP + f64::from(row) * FLOOR;
            let shadow = Ink::of(0x000000).faded(0.35);
            canvas.rectangle((LEFT, y + FLOOR - 4.0), (WALLS, 4.0), shadow);
            let floor = self.floor + ABOVE - row;
            let label = labels.next().map_or("", String::as_str);
            if floor >= 1 {
                self.level(&mut canvas, y, (floor, label), palette);
            }
        }

        // The Tower is lost in the night: nobody ever sees its top.
        let reach = FLOOR * 1.6;
        let inks = [(0.0, palette.sky_top), (1.0, palette.sky_top.faded(0.0))];
        let night = straight_shade((0.0, TOP), (0.0, TOP + reach), &inks);
        canvas.rectangle((LEFT - 2.0, TOP - 2.0), (WALLS + 4.0, reach), night);
        arrow_up(&mut canvas, (MIDDLE, TOP + 14.0), 12.0);

        let (base, size) = ((LEFT - 16.0, foot), (WALLS + 32.0, 22.0));
        bricks(&mut canvas, base, size, palette.dark_stone, 11.0);
        let plate_at = (MIDDLE, foot + 54.0);
        plate(&mut canvas, plate_at, &self.title, palette.dark_stone);
        if let Some(panel) = panel {
            panel.write(&mut canvas, (WIDTH, TOP), walls);
        }
        Some(canvas)
    }

    /// One floor, its top being at `y`.
    fn level(&self, canvas: &mut Canvas, y: f64, (floor, label): (i32, &str), palette: &Palette) {
        let is_here = floor == self.floor;
        let is_done = floor < self.floor;
        // Lit where the player is, still warm under them, dark above.
        let window = if is_here {
            LIT_WINDOW
        } else if is_done {
            LIT_WINDOW.faded(0.3)
        } else {
            palette.sky_top
        };
        for x in [LEFT + 40.0, RIGHT - 70.0] {
            let shape = Outline::rounded(x, y + 12.0, 30.0, FLOOR - 26.0, 12.0);
            canvas.fill(&shape, window);
        }
        let middle = y + FLOOR / 2.0 - 2.0;
        if is_here {
            let frame = Outline::rounded(LEFT + 4.0, y + 3.0, WALLS - 8.0, FLOOR - 10.0, 8.0);
            canvas.stroke(&frame, &pen(2.5), GOLD);
            pawn(canvas, (MIDDLE - 70.0, middle), 20.0);
        }
        let size = if is_here { 19.0 } else { 16.0 };
        let ink = if is_here || is_done { TEXT } else { FAINT_TEXT };
        canvas.write(label, (MIDDLE + 10.0, middle), size, ink, Side::Center);
        if self.boss_every > 0 && floor % self.boss_every == 0 {
            let color = color_of(RoomKind::Boss);
            let ink = if is_done { color.faded(0.5) } else { color };
            let place = (RIGHT - 100.0, middle);
            sign(canvas, RoomKind::Boss, place, 20.0, ink);
        }
        if is_done {
            check(canvas, (LEFT + 100.0, middle), 14.0);
        }
    }
}

impl TowerPanel {
    fn write(&self, canvas: &mut Canvas, (x, y): (f64, f64), height: f64) {
        let sheet = Outline::rounded(x, y, PANEL, height, 12.0);
        canvas.fill(&sheet, Ink::of(0xffffff).faded(0.05));
        canvas.stroke(&sheet, &pen(1.5), Ink::of(0xc4a8ff).faded(0.22));
        let mut line = |text: &str, lower: f64, size: f64, ink: Ink| {
            let text = shortened(text, size, PANEL - 36.0);
            canvas.write(&text, (x + 18.0, y + lower), size, ink, Side::Left);
        };
        line(&self.title, 30.0, 20.0, GOLD);
        let mut lower = 68.0;
        let mut ink = TEXT;
        for text in self.lines.iter().take(MOST_LINES) {
            line(text, lower, 15.0, ink);
            lower += 30.0;
            ink = FAINT_TEXT;
        }
    }
}
