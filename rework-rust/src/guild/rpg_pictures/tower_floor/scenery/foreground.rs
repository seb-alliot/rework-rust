//! Over the walls and under the rooms: snow, flames, water, mist and light.
use guild_rpg::{chance::SeededRng, tower::choices::Mood};

use super::{
    Scene,
    small_things::{icicles, sparkle},
};
use crate::{
    drawing::{Canvas, Ink, Outline, pen, round_shade, straight_shade},
    tower_look::{marks::flame, palettes::RED},
};

impl Scene {
    /// `merlons`: where each stands, and how wide it is.
    pub fn foreground(&self, canvas: &mut Canvas, merlons: &[(f64, f64)]) {
        let mut luck = self.luck(0x1b87_3593);
        match self.mood {
            Mood::Frost => self.snow(canvas, merlons, &mut luck),
            Mood::Burning => self.flames(canvas, &mut luck),
            Mood::Flooded => self.water(canvas),
            Mood::Blessed => {
                self.edge(canvas, 1.5, 3.0, Ink::of(0xfbbf24).faded(0.45));
                for _ in 0..12 {
                    let x = self.x + luck.draw() * self.walls_width;
                    let y = self.top + luck.draw() * (self.merlon + 12.0);
                    sparkle(canvas, x, y, 3.0 + luck.draw() * 3.0);
                }
            }
            Mood::Mist => self.mist(canvas, &mut luck),
            Mood::Moonless => self.veil(canvas, Ink::of(0x000000).faded(0.22)),
            Mood::None => {}
        }
    }

    /// A line along the inside of the walls.
    fn edge(&self, canvas: &mut Canvas, inset: f64, width: f64, ink: Ink) {
        let edge = Outline::at(self.x, self.y, 1.0).rectangle(
            (inset, inset),
            (
                self.walls_width - inset * 2.0,
                self.walls_height - inset * 2.0,
            ),
        );
        canvas.stroke(&edge, &pen(width), ink);
    }

    /// The same colour over the whole Tower.
    fn veil(&self, canvas: &mut Canvas, ink: Ink) {
        let size = (self.walls_width + 28.0, self.bottom() + 22.0 - self.top);
        canvas.rectangle((self.x - 14.0, self.top), size, ink);
    }

    fn snow(&self, canvas: &mut Canvas, merlons: &[(f64, f64)], luck: &mut SeededRng) {
        let snow = Ink::of(0xf8fafc).faded(0.92);
        for (x, width) in merlons {
            let cap = Outline::rounded(x - 1.0, self.top - 3.0, width + 2.0, 7.0, 3.0);
            canvas.fill(&cap, snow);
        }
        let (x, width) = (self.x - 7.0, self.walls_width + 14.0);
        let walk = self.top + self.merlon - 3.0;
        canvas.fill(&Outline::rounded(x, walk, width, 6.0, 3.0), snow);

        let ice = Ink::of(0xe0f2fe);
        let start = (self.x - 6.0, self.under_the_walk());
        icicles(canvas, start, self.walls_width + 12.0, luck, ice.faded(0.9));
        self.edge(canvas, self.wall * 0.3, self.wall * 0.6, ice.faded(0.35));
    }

    fn flames(&self, canvas: &mut Canvas, luck: &mut SeededRng) {
        let soot = Ink::of(0x000000);
        let inks = [(0.0, soot.faded(0.0)), (1.0, soot.faded(0.35))];
        let from = (0.0, self.y + self.walls_height * 0.6);
        let shade = straight_shade(from, (0.0, self.bottom()), &inks);
        let size = (self.walls_width, self.walls_height);
        canvas.rectangle((self.x, self.y), size, shade);

        let foot = self.bottom() + 22.0;
        let mut x = self.x - 10.0;
        while x < self.right() + 14.0 {
            let height = 18.0 + luck.draw() * 22.0;
            let place = (x + luck.draw() * 6.0, foot);
            flame(canvas, place, 16.0, height, RED.faded(0.85));
            let place = (x + 3.0 + luck.draw() * 4.0, foot);
            let orange = Ink::of(0xfb923c).faded(0.9);
            flame(canvas, place, 10.0, height * 0.7, orange);
            let place = (x + 4.0 + luck.draw() * 3.0, foot);
            let yellow = Ink::of(0xfde047).faded(0.95);
            flame(canvas, place, 5.0, height * 0.4, yellow);
            x += 16.0;
        }
    }

    fn water(&self, canvas: &mut Canvas) {
        let top = self.bottom() - self.wall * 0.6;
        let inks = [
            (0.0, Ink::of(0x38bdf8).faded(0.35)),
            (1.0, Ink::of(0x0e7490).faded(0.6)),
        ];
        let shade = straight_shade((0.0, top), (0.0, self.height), &inks);
        canvas.rectangle((0.0, top), (self.width, self.height - top), shade);
        for row in 0..3 {
            let row = f64::from(row);
            let y = top + 4.0 + row * 14.0;
            let height = |x: f64| y + ((x + row * 17.0) / 11.0).sin() * 2.5;
            let mut wave = Outline::from(0.0, height(0.0));
            let mut x = 4.0;
            while x <= self.width {
                wave = wave.line(x, height(x));
                x += 4.0;
            }
            canvas.stroke(&wave, &pen(2.0), Ink::of(0xbae6fd).faded(0.6));
        }
    }

    /// A veil, and curls of mist at the foot of the Tower then along its walls.
    fn mist(&self, canvas: &mut Canvas, luck: &mut SeededRng) {
        const REACH: f64 = 34.0;
        let mist = Ink::of(0xe2e8f0);
        self.veil(canvas, mist.faded(0.14));
        let inks = [(0.0, mist.faded(0.28)), (1.0, mist.faded(0.0))];
        for curl in 0..14 {
            let x = self.x - 20.0 + luck.draw() * (self.walls_width + 40.0);
            let y = if curl < 8 {
                self.bottom() - 10.0 + luck.draw() * 30.0
            } else {
                self.y + luck.draw() * self.walls_height
            };
            let shade = round_shade((x, y), 2.0, REACH, &inks);
            canvas.fill(&Outline::circle(x, y, REACH), shade);
        }
    }
}
