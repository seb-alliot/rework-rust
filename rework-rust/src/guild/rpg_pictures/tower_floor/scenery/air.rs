//! Behind the Tower: lights, rain, snow, embers and mist.
use std::f64::consts::PI;

use guild_rpg::tower::choices::Mood;

use super::Scene;
use crate::drawing::{Canvas, Ink, Outline, pen, round_shade, straight_shade};

impl Scene {
    pub fn air(&self, canvas: &mut Canvas) {
        let (width, height) = (self.width, self.height);
        let mut luck = self.luck(0x2545_f491);
        match self.mood {
            Mood::Blessed => self.blessing(canvas),
            Mood::Burning => {
                let heat = Ink::of(0xf97316);
                let inks = [(0.0, heat.faded(0.0)), (1.0, heat.faded(0.4))];
                let shade = straight_shade((0.0, height * 0.35), (0.0, height), &inks);
                canvas.rectangle((0.0, 0.0), (width, height), shade);
                for _ in 0..40 {
                    let ember = if luck.happens(0.5) {
                        Ink::of(0xfb923c).faded(0.8)
                    } else {
                        Ink::of(0xfde047).faded(0.7)
                    };
                    let (x, y) = (luck.draw() * width, luck.draw() * height);
                    let radius = 1.0 + luck.draw() * 1.8;
                    canvas.fill(&Outline::circle(x, y, radius), ember);
                }
            }
            Mood::Flooded => {
                let rain = pen(1.2);
                for _ in 0..90 {
                    let (x, y) = (luck.draw() * width, luck.draw() * height);
                    let drop = Outline::from(x, y).line(x - 4.0, y + 12.0);
                    canvas.stroke(&drop, &rain, Ink::of(0x7dd3fc).faded(0.28));
                }
            }
            Mood::Frost => {
                for _ in 0..70 {
                    let (x, y) = (luck.draw() * width, luck.draw() * height);
                    let radius = 0.8 + luck.draw() * 1.8;
                    let flake = Outline::circle(x, y, radius);
                    canvas.fill(&flake, Ink::of(0xf1f5f9).faded(0.85));
                }
            }
            Mood::Mist => {
                let mist = Ink::of(0xe2e8f0);
                let inks = [
                    (0.0, mist.faded(0.0)),
                    (0.5, mist.faded(0.24)),
                    (1.0, mist.faded(0.0)),
                ];
                for band in 0..5 {
                    let middle = height * (0.15 + f64::from(band) * 0.18) + luck.draw() * 20.0;
                    let (top, bottom) = (middle - 30.0, middle + 30.0);
                    let shade = straight_shade((0.0, top), (0.0, bottom), &inks);
                    canvas.rectangle((0.0, top), (width, 60.0), shade);
                }
            }
            Mood::Moonless => {
                let night = Ink::of(0x000000).faded(0.45);
                canvas.rectangle((0.0, 0.0), (width, height), night);
            }
            Mood::None => {}
        }
    }

    /// A golden light at the top, and its rays.
    fn blessing(&self, canvas: &mut Canvas) {
        const RAYS: u32 = 9;
        let x = self.x + self.walls_width / 2.0;
        let gold = Ink::of(0xfbbf24);
        let inks = [(0.0, gold.faded(0.35)), (1.0, gold.faded(0.0))];
        let light = round_shade((x, self.top), 10.0, self.walls_width * 0.9, &inks);
        canvas.rectangle((0.0, 0.0), (self.width, self.height), light);
        for ray in 0..RAYS {
            let angle = PI * (1.05 + f64::from(ray) * 0.1);
            let ray = Outline::at(x, self.top, self.width)
                .jump(0.0, 0.0)
                .line(angle.cos(), angle.sin());
            canvas.stroke(&ray, &pen(6.0), Ink::of(0xfde68a).faded(0.14));
        }
    }
}
