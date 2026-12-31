//! What is laid over the rooms: who is there, what is left to do, what was won.
use std::f64::consts::PI;

use guild_rpg::chance::js_numbers::rounded;

use super::palettes::{DONE, FAINT_TEXT, GOLD, NIGHT, RED, TEXT};
use crate::drawing::{Canvas, Ink, Outline, Side, pen, round_shade, soft_pen, width_of};

/// A red disc, and what is written on it at `size` times its radius.
fn alarm(canvas: &mut Canvas, (x, y): (f64, f64), radius: f64, text: &str, size: f64) {
    let disc = Outline::circle(x, y, radius);
    canvas.fill(&disc, RED);
    canvas.stroke(&disc, &pen(2.0), NIGHT);
    let size = rounded(radius * size);
    canvas.write(text, (x, y + 0.5), size, TEXT, Side::Center);
}

/// How many traits the creature of the room has.
pub fn badge(canvas: &mut Canvas, place: (f64, f64), radius: f64, traits: usize) {
    alarm(canvas, place, radius, &traits.to_string(), 1.3);
}

/// The room isn't what it looks like.
pub fn warning(canvas: &mut Canvas, place: (f64, f64), radius: f64) {
    alarm(canvas, place, radius, "!", 1.4);
}

/// The strength of the room, its bottom right corner being here: red when it is stronger
/// than usual, green when it is weaker.
pub fn strength(canvas: &mut Canvas, (right, bottom): (f64, f64), size: f64, percent: i32) {
    let text = format!("×{}", f64::from(percent) / 100.0);
    let width = width_of(&text, size) + 6.0;
    let (left, top) = (right - width, bottom - size - 4.0);
    let plate = Outline::rounded(left, top, width, size + 4.0, 4.0);
    let ink = if percent > 100 {
        RED
    } else {
        Ink::of(0x22c55e)
    };
    canvas.fill(&plate, ink);
    let middle = (right - width / 2.0, bottom - size / 2.0 - 2.0);
    canvas.write(&text, middle, size, NIGHT, Side::Center);
}

/// A key of the sealed stairs, its bottom left corner being here.
pub fn key(canvas: &mut Canvas, (x, y): (f64, f64), size: f64) {
    let key = Outline::at(x, y, size)
        .arc((0.3, -0.3), 0.25, 0.0, PI * 2.0)
        .jump(0.5, -0.5)
        .line(1.0, -1.0)
        .jump(0.8, -0.8)
        .line(0.95, -0.65);
    canvas.stroke(&key, &pen((size / 5.0).max(2.0)), GOLD);
}

/// A square hidden by the fog. `seed` moves its cloud a little: the fog is never even.
pub fn fog(canvas: &mut Canvas, (x, y): (f64, f64), size: f64, seed: i32) {
    canvas.rectangle((x, y), (size, size), NIGHT.faded(0.92));
    let shift = f64::from(seed % 7) / 7.0;
    let cloud = Outline::at(x, y, size).disc(0.3 + shift * 0.4, 0.45, 0.3);
    canvas.fill(&cloud, FAINT_TEXT.faded(0.07));
}

/// The pennant of a room the clan conquered, its top being here.
pub fn pennant(canvas: &mut Canvas, (x, y): (f64, f64), size: f64) {
    let shape = || Outline::at(x, y, size).jump(0.0, 0.0);
    let pole = shape().line(0.0, 1.0);
    canvas.stroke(&pole, &pen((size * 0.12).max(1.5)), TEXT);
    let cloth = shape().line(0.8, 0.25).line(0.0, 0.5).closed();
    canvas.fill(&cloth, GOLD);
}

/// The flag of the record of the server.
pub fn record_flag(canvas: &mut Canvas, (x, y): (f64, f64), size: f64) {
    let shape = || Outline::at(x, y, size);
    let pole = shape().jump(-0.5, 1.0).line(-0.5, -1.0);
    canvas.stroke(&pole, &pen(2.0), TEXT);
    let cloth = shape()
        .jump(-0.5, -1.0)
        .line(1.0, -0.55)
        .line(-0.5, -0.1)
        .closed();
    canvas.fill(&cloth, GOLD);
}

pub fn check(canvas: &mut Canvas, (x, y): (f64, f64), size: f64) {
    let check = Outline::at(x, y, size)
        .jump(-0.4, 0.0)
        .line(-0.1, 0.3)
        .line(0.45, -0.35);
    canvas.stroke(&check, &soft_pen((size / 6.0).max(2.0)), DONE);
}

/// The player, in a golden light.
pub fn pawn(canvas: &mut Canvas, (x, y): (f64, f64), size: f64) {
    let inks = [(0.0, GOLD.faded(0.55)), (1.0, GOLD.faded(0.0))];
    let light = round_shade((x, y), 0.0, size, &inks);
    canvas.fill(&Outline::circle(x, y, size), light);
    let head = Outline::at(x, y, size).disc(0.0, -0.28, 0.22);
    let body = Outline::at(x, y, size)
        .jump(-0.32, 0.45)
        .curve((0.0, -0.2), 0.32, 0.45)
        .closed();
    for part in [head, body] {
        canvas.fill(&part, GOLD);
        canvas.stroke(&part, &pen(2.0), NIGHT);
    }
}

/// The eye of a wandering monster, in the room it stands in.
pub fn wanderer(canvas: &mut Canvas, (x, y): (f64, f64), size: f64) {
    let shape = || Outline::at(x, y, size);
    canvas.fill(&shape().oval((0.0, 0.0), (1.4, 1.0), 0.0), RED);
    canvas.fill(&shape().disc(0.0, 0.0, 0.5), NIGHT);
}

/// A room of the guide the player never met.
pub fn padlock(canvas: &mut Canvas, (x, y): (f64, f64), size: f64) {
    let shackle = Outline::at(x, y, size).arc((0.0, -0.1), 0.22, PI, 0.0);
    canvas.stroke(&shackle, &pen((size * 0.12).max(2.0)), FAINT_TEXT);
    let (left, top) = (x - size * 0.32, y - size * 0.1);
    let body = Outline::rounded(left, top, size * 0.64, size * 0.5, size * 0.08);
    canvas.fill(&body, FAINT_TEXT);
}

pub fn arrow_up(canvas: &mut Canvas, (x, y): (f64, f64), size: f64) {
    let arrow = Outline::at(x, y, size)
        .jump(0.0, -1.0)
        .line(0.8, 0.0)
        .line(-0.8, 0.0)
        .closed();
    canvas.fill(&arrow, FAINT_TEXT);
}

/// A flame, its foot being here.
pub fn flame(canvas: &mut Canvas, (x, y): (f64, f64), width: f64, height: f64, ink: Ink) {
    let (pull, foot) = (width * 0.7, width * 0.45);
    let flame = Outline::at(x, y, 1.0)
        .jump(0.0, -height)
        .curve((pull, -height * 0.35), foot, 0.0)
        .line(-foot, 0.0)
        .curve((-pull, -height * 0.35), 0.0, -height)
        .closed();
    canvas.fill(&flame, ink);
}
