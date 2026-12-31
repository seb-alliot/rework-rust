//! What lies in a corner of the empty rooms.
use std::f64::consts::PI;

use guild_rpg::{chance::SeededRng, tower::choices::Theme};

use super::{
    Scene,
    small_things::{cobweb, crack, rune, skull},
};
use crate::{
    drawing::{Canvas, Ink, Outline, pen, soft_pen},
    tower_look::{
        marks::flame,
        palettes::{GOLD, RED},
    },
};

#[derive(Clone, Copy)]
enum Prop {
    Bones,
    Crack,
    Cobweb,
    Pebbles,
    Moss,
    Mushroom,
    Skull,
    Candle,
    Crystal,
    Ember,
    Rune,
}

const fn props_of(theme: Theme) -> [Prop; 4] {
    use Prop::*;
    match theme {
        Theme::Auto | Theme::Stone => [Bones, Crack, Cobweb, Pebbles],
        Theme::Moss => [Moss, Mushroom, Pebbles, Bones],
        Theme::Crypt => [Skull, Bones, Cobweb, Candle],
        Theme::Ice => [Crystal, Crack, Pebbles, Bones],
        Theme::Forge => [Ember, Crack, Pebbles, Bones],
        Theme::Arcane => [Rune, Crystal, Candle, Cobweb],
        Theme::Abyss => [Crack, Bones, Rune, Skull],
    }
}

/// A number for a room, the same each time the floor is drawn (FNV-1a).
fn number_of(id: &str, seed: i32) -> i32 {
    let start = seed.cast_unsigned() ^ 0x811c_9dc5;
    let hash = id.encode_utf16().fold(start, |hash, letter| {
        (hash ^ u32::from(letter)).wrapping_mul(0x0100_0193)
    });
    hash.cast_signed()
}

impl Scene {
    /// Lays something in a corner of the empty room `id`, drawn as a square `size` wide.
    pub fn prop(&self, canvas: &mut Canvas, id: &str, (x, y): (f64, f64), size: f64) {
        let mut luck = SeededRng::new(number_of(id, self.seed));
        // One empty room out of three stays bare: things everywhere would no longer be seen.
        if luck.happens(0.33) {
            return;
        }
        let prop = luck.one_of(props_of(self.theme));
        canvas.opacity = 0.65;
        self.lay(canvas, prop, (x, y), size, &mut luck);
        canvas.opacity = 1.0;
    }

    fn lay(
        &self,
        canvas: &mut Canvas,
        prop: Prop,
        (left, top): (f64, f64),
        room: f64,
        luck: &mut SeededRng,
    ) {
        let (x, y) = (left + room * 0.24, top + room * 0.76);
        let size = room * 0.13;
        let bone = Ink::of(0xe2e8f0);
        let candle = Ink::of(0xfef3c7);
        let magic = Ink::of(0xe879f9);
        let shape = || Outline::at(x, y, size);
        match prop {
            Prop::Bones => {
                let bones = shape()
                    .jump(-1.0, 0.4)
                    .line(1.0, -0.4)
                    .jump(-1.0, -0.4)
                    .line(1.0, 0.4);
                canvas.stroke(&bones, &soft_pen((size * 0.35).max(1.5)), bone);
            }
            Prop::Crack => {
                let line = (&pen(1.4), Ink::of(0x000000).faded(0.7));
                crack(canvas, (x, y - size * 1.2), size * 2.4, luck, line);
            }
            Prop::Cobweb => {
                let corner = (left + 1.0, top + room - 1.0);
                cobweb(canvas, corner, (1.0, -1.0), room * 0.34);
            }
            Prop::Pebbles => {
                for (across, down, radius) in
                    [(-0.6, 0.2, 0.45), (0.3, 0.4, 0.35), (0.5, -0.3, 0.3)]
                {
                    let pebble = shape().disc(across, down, radius);
                    canvas.fill(&pebble, Ink::of(0x94a3b8));
                }
            }
            Prop::Moss => {
                let moss = shape().oval((0.0, 0.0), (1.2, 0.6), 0.0);
                canvas.fill(&moss, Ink::of(0x4ade80));
            }
            Prop::Mushroom => {
                let foot = (x - size * 0.18, y - size * 0.2);
                canvas.rectangle(foot, (size * 0.36, size * 0.8), candle);
                let cap = shape().arc((0.0, -0.2), 0.6, PI, 0.0);
                canvas.fill(&cap, RED);
            }
            Prop::Skull => skull(canvas, (x, y), size * 0.8, bone),
            Prop::Candle => {
                let wick = (x, y - size * 0.5);
                let corner = (x - size * 0.25, wick.1);
                canvas.rectangle(corner, (size * 0.5, size * 1.1), candle);
                flame(canvas, wick, size * 0.5, size * 0.9, GOLD);
            }
            Prop::Crystal => {
                let crystal = shape()
                    .jump(0.0, -1.2)
                    .line(0.5, 0.0)
                    .line(0.0, 0.5)
                    .line(-0.5, 0.0)
                    .closed();
                let is_magic = self.theme == Theme::Arcane;
                let ink = if is_magic { magic } else { Ink::of(0x7dd3fc) };
                canvas.fill(&crystal, ink);
            }
            Prop::Ember => {
                for (across, down) in [(-0.5, 0.2), (0.2, 0.5), (0.5, -0.2)] {
                    let ember = shape().disc(across, down, 0.28);
                    canvas.fill(&ember, Ink::of(0xfb923c));
                }
            }
            Prop::Rune => {
                let is_dark = self.theme == Theme::Abyss;
                let ink = if is_dark { Ink::of(0x818cf8) } else { magic };
                rune(canvas, (x, y), size * 0.8, luck, (&pen(1.4), ink));
            }
        }
    }
}
