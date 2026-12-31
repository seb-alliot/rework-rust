//! The small things found on the walls and in the empty rooms.
use std::f64::consts::{FRAC_PI_2, PI};

use guild_rpg::chance::SeededRng;
use tiny_skia::Stroke;

use crate::{
    drawing::{Canvas, Ink, Outline, pen, round_shade},
    tower_look::marks::flame,
};

const COBWEB: Ink = Ink::of(0xe2e8f0).faded(0.4);

/// Icicles hanging from a line that starts here.
pub fn icicles(
    canvas: &mut Canvas,
    (x, y): (f64, f64),
    width: f64,
    luck: &mut SeededRng,
    ink: Ink,
) {
    let mut place = x + 4.0;
    while place < x + width - 4.0 {
        let length = 5.0 + luck.draw() * 12.0;
        let icicle = Outline::from(place - 3.0, y)
            .line(place + 3.0, y)
            .line(place, y + length)
            .closed();
        canvas.fill(&icicle, ink);
        place += 9.0 + luck.draw() * 8.0;
    }
}

pub fn crack(
    canvas: &mut Canvas,
    (x, y): (f64, f64),
    length: f64,
    luck: &mut SeededRng,
    (line, ink): (&Stroke, Ink),
) {
    let (mut left, mut top) = (x, y);
    let mut crack = Outline::from(x, y);
    for _ in 0..3 {
        left += (luck.draw() - 0.5) * length * 0.6;
        top += length / 3.0;
        crack = crack.line(left, top);
    }
    canvas.stroke(&crack, line, ink);
}

pub fn rune(
    canvas: &mut Canvas,
    (x, y): (f64, f64),
    size: f64,
    luck: &mut SeededRng,
    (line, ink): (&Stroke, Ink),
) {
    canvas.stroke(&Outline::circle(x, y, size), line, ink);
    let (up, along) = (luck.draw() * PI).sin_cos();
    let strokes = Outline::at(x, y, size)
        .jump(along, up)
        .line(-along, -up)
        .jump(0.0, -0.6)
        .line(0.0, 0.6);
    canvas.stroke(&strokes, line, ink);
}

pub fn sparkle(canvas: &mut Canvas, x: f64, y: f64, size: f64) {
    let sparkle = Outline::at(x, y, size)
        .jump(0.0, -1.0)
        .line(0.25, -0.25)
        .line(1.0, 0.0)
        .line(0.25, 0.25)
        .line(0.0, 1.0)
        .line(-0.25, 0.25)
        .line(-1.0, 0.0)
        .line(-0.25, -0.25)
        .closed();
    canvas.fill(&sparkle, Ink::of(0xfde68a).faded(0.9));
}

pub fn skull(canvas: &mut Canvas, (x, y): (f64, f64), size: f64, ink: Ink) {
    let shape = || Outline::at(x, y, size);
    let skull = shape()
        .arc((0.0, -0.15), 1.0, PI, 0.0)
        .line(0.65, 0.7)
        .line(-0.65, 0.7)
        .closed();
    canvas.fill(&skull, ink);
    for side in [-0.38, 0.38] {
        let eye = shape().disc(side, 0.0, 0.24);
        canvas.fill(&eye, Ink::of(0x0f0c18).faded(0.9));
    }
}

/// A cobweb in a corner: `ways` is 1 or -1 towards the inside, across then down.
pub fn cobweb(canvas: &mut Canvas, (x, y): (f64, f64), ways: (f64, f64), size: f64) {
    const SPOKES: u32 = 4;
    let line = pen(1.0);
    let end = |spoke: u32, away: f64| {
        let angle = f64::from(spoke) / f64::from(SPOKES) * FRAC_PI_2;
        (angle.cos() * away * ways.0, angle.sin() * away * ways.1)
    };
    for spoke in 0..=SPOKES {
        let (across, down) = end(spoke, 1.0);
        let spoke = Outline::at(x, y, size).jump(0.0, 0.0).line(across, down);
        canvas.stroke(&spoke, &line, COBWEB);
    }
    for away in [0.4, 0.7, 1.0] {
        let first = end(0, away);
        let start = Outline::at(x, y, size).jump(first.0, first.1);
        let ring = (1..=SPOKES).fold(start, |ring, spoke| {
            let (across, down) = end(spoke, away);
            ring.line(across, down)
        });
        canvas.stroke(&ring, &line, COBWEB);
    }
}

pub fn torch(canvas: &mut Canvas, (x, y): (f64, f64), ink: Ink) {
    const REACH: f64 = 22.0;
    let inks = [(0.0, ink.faded(0.45)), (1.0, ink.faded(0.0))];
    let light = round_shade((x, y - 6.0), 1.0, REACH, &inks);
    canvas.fill(&Outline::circle(x, y - 6.0, REACH), light);
    canvas.rectangle((x - 2.0, y - 2.0), (4.0, 10.0), Ink::of(0x5b4636));
    canvas.rectangle((x - 4.0, y - 3.0), (8.0, 3.0), Ink::of(0x3f3128));
    let foot = (x, y - 3.0);
    flame(canvas, foot, 8.0, 12.0, ink);
    flame(canvas, foot, 4.0, 7.0, Ink::of(0xfef3c7).faded(0.9));
}
