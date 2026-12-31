//! What time left on the walls: moss, ice, cracks, cobwebs, and the torches.
use std::f64::consts::PI;

use guild_rpg::{chance::SeededRng, tower::choices::Theme};

use super::{
    Scene,
    small_things::{cobweb, crack, icicles, rune, skull, torch},
};
use crate::drawing::{Canvas, Halo, Ink, Outline, pen};

impl Scene {
    pub fn walls(&self, canvas: &mut Canvas) {
        let mut luck = self.luck(0x68e3_1da4);
        self.wear(canvas, &mut luck);
        self.cobwebs(canvas, &mut luck);

        let torches = if self.walls_height > 260.0 { 2 } else { 1 };
        for x in [self.x + self.wall / 2.0, self.right() - self.wall / 2.0] {
            for place in 0..torches {
                let share = (f64::from(place) + 0.5) / f64::from(torches);
                let shift = (luck.draw() - 0.5) * self.walls_height * 0.2;
                let y = self.y + self.walls_height * share + shift;
                torch(canvas, (x, y), self.palette.torch);
            }
        }
    }

    /// `count` places on the walls and on their foot.
    fn places(&self, count: usize, luck: &mut SeededRng) -> Vec<(f64, f64)> {
        let mut place = || {
            let side = luck.draw();
            if side < 0.7 {
                let depth = luck.draw() * self.wall;
                let is_left = side < 0.35;
                let x = if is_left {
                    self.x + depth
                } else {
                    self.right() - depth
                };
                return (x, self.y + luck.draw() * self.walls_height);
            }
            let x = self.x - 14.0 + luck.draw() * (self.walls_width + 28.0);
            (x, self.bottom() + luck.draw() * 22.0)
        };
        // All of them before anything is drawn there: the luck follows this order.
        (0..count).map(|_| place()).collect()
    }

    fn cracks(
        &self,
        canvas: &mut Canvas,
        luck: &mut SeededRng,
        (count, length): (usize, f64),
        (width, ink): (f64, Ink),
    ) {
        for place in self.places(count, luck) {
            crack(canvas, place, length, luck, (&pen(width), ink));
        }
    }

    /// What the look of the floor does to its walls.
    fn wear(&self, canvas: &mut Canvas, luck: &mut SeededRng) {
        match self.theme {
            Theme::Moss => self.moss(canvas, luck),
            Theme::Crypt => {
                const SKULLS: u32 = 3;
                for place in 0..SKULLS {
                    let share = (f64::from(place) + 0.5) / f64::from(SKULLS);
                    let shift = (luck.draw() - 0.5) * 30.0;
                    let x = self.x + self.walls_width * share + shift;
                    let bone = Ink::of(0xe2e8f0).faded(0.8);
                    skull(canvas, (x, self.bottom() + 11.0), 7.0, bone);
                }
            }
            Theme::Ice => {
                let ice = Ink::of(0xbae6fd);
                let (width, height) = (self.walls_width, self.walls_height);
                let edge = Outline::at(self.x, self.y, 1.0)
                    .rectangle((1.0, 1.0), (width - 2.0, height - 2.0));
                canvas.stroke(&edge, &pen(2.0), ice.faded(0.55));
                let start = (self.x - 6.0, self.under_the_walk());
                icicles(canvas, start, width + 12.0, luck, ice.faded(0.8));
            }
            Theme::Forge => {
                canvas.halo = Some(Halo {
                    ink: Ink::of(0xf97316),
                    blur: 8.0,
                });
                let ember = Ink::of(0xfb923c).faded(0.8);
                self.cracks(canvas, luck, (7, 16.0), (1.6, ember));
            }
            Theme::Arcane => {
                let magic = Ink::of(0xe879f9);
                canvas.halo = Some(Halo {
                    ink: magic,
                    blur: 10.0,
                });
                let line = pen(1.5);
                for place in self.places(6, luck) {
                    rune(canvas, place, 6.0, luck, (&line, magic.faded(0.75)));
                }
            }
            Theme::Abyss => {
                canvas.halo = Some(Halo {
                    ink: Ink::of(0x6366f1),
                    blur: 10.0,
                });
                let void = Ink::of(0x818cf8).faded(0.6);
                self.cracks(canvas, luck, (6, 22.0), (2.0, void));
            }
            Theme::Auto | Theme::Stone => {
                let shadow = Ink::of(0x000000).faded(0.35);
                self.cracks(canvas, luck, (5, 14.0), (1.4, shadow));
            }
        }
        canvas.halo = None;
    }

    /// Moss on the walls, and ivy hanging from the walk.
    fn moss(&self, canvas: &mut Canvas, luck: &mut SeededRng) {
        let green = Ink::of(0x4ade80);
        for place in self.places(16, luck) {
            let ink = if luck.happens(0.5) {
                green.faded(0.35)
            } else {
                Ink::of(0x22c55e).faded(0.45)
            };
            let radii = (5.0 + luck.draw() * 7.0, 3.0 + luck.draw() * 4.0);
            let tilt = luck.draw() * PI;
            let moss = Outline::at(place.0, place.1, 1.0).oval((0.0, 0.0), radii, tilt);
            canvas.fill(&moss, ink);
        }
        let top = self.under_the_walk();
        for _ in 0..5 {
            let x = self.x + 10.0 + luck.draw() * (self.walls_width - 20.0);
            let length = 14.0 + luck.draw() * 26.0;
            let ivy =
                Outline::from(x, top).curve((x + 6.0, top + length / 2.0), x - 2.0, top + length);
            canvas.stroke(&ivy, &pen(2.0), green.faded(0.55));
        }
    }

    /// Cobwebs in some of the corners.
    fn cobwebs(&self, canvas: &mut Canvas, luck: &mut SeededRng) {
        for (y, down) in [(self.y, 1.0), (self.bottom(), -1.0)] {
            for (x, across) in [(self.x, 1.0), (self.right(), -1.0)] {
                if luck.happens(0.45) {
                    cobweb(canvas, (x, y), (across, down), self.wall * 1.3);
                }
            }
        }
    }
}
