//! The night, and the stones of the Tower.
use guild_rpg::chance::js_numbers::rounded;

use super::palettes::{FAINT_TEXT, GOLD, MORTAR, Palette, STAR};
use crate::drawing::{Canvas, Ink, Outline, Side, pen, round_shade, straight_shade, width_of};

/// A sky whose stars never move: the same Tower doesn't twinkle at each click.
/// `moon` is where the moon is, on a night that has one.
pub fn sky(
    canvas: &mut Canvas,
    (width, height): (f64, f64),
    palette: &Palette,
    moon: Option<(f64, f64)>,
) {
    let inks = [(0.0, palette.sky_top), (1.0, palette.sky_bottom)];
    let shade = straight_shade((0.0, 0.0), (0.0, height), &inks);
    canvas.rectangle((0.0, 0.0), (width, height), shade);

    let mut seed: u64 = 7;
    let mut next = || {
        seed = seed * 16_807 % 2_147_483_647;
        seed as f64 / 2_147_483_647.0
    };
    for _ in 0..palette.stars {
        let radius = if next() < 0.85 { 1.0 } else { 1.8 };
        let (x, y) = (next() * width, next() * height * 0.8);
        canvas.fill(&Outline::circle(x, y, radius), STAR);
    }
    if let Some((x, y)) = moon {
        crescent(canvas, x, y, palette.sky_top);
    }
}

/// The moon and the light around it.
fn crescent(canvas: &mut Canvas, x: f64, y: f64, sky: Ink) {
    const RADIUS: f64 = 15.0;
    const MOONLIGHT: Ink = Ink::of(0xfef3c7);

    let reach = RADIUS * 2.6;
    let inks = [(0.0, MOONLIGHT.faded(0.22)), (1.0, MOONLIGHT.faded(0.0))];
    let light = round_shade((x, y), RADIUS * 0.5, reach, &inks);
    canvas.fill(&Outline::circle(x, y, reach), light);
    canvas.fill(&Outline::circle(x, y, RADIUS), MOONLIGHT);
    // The sky bites into the moon.
    let bite = Outline::circle(x + RADIUS * 0.45, y - RADIUS * 0.2, RADIUS * 0.85);
    canvas.fill(&bite, sky);
}

/// A wall whose bricks are `brick` high and twice as wide, each row shifted by half.
pub fn bricks(
    canvas: &mut Canvas,
    (x, y): (f64, f64),
    (width, height): (f64, f64),
    stone: Ink,
    brick: f64,
) {
    canvas.rectangle((x, y), (width, height), stone);
    // A line of mortar, one point thick, that never leaves the wall.
    let mut mortar = |left: f64, top: f64, right: f64, bottom: f64| {
        let (left, top) = (left.max(x), top.max(y));
        let (right, bottom) = (right.min(x + width), bottom.min(y + height));
        if left < right && top < bottom {
            canvas.rectangle((left, top), (right - left, bottom - top), MORTAR);
        }
    };
    let mut top = y;
    let mut is_shifted = false;
    while top < y + height {
        mortar(x, top - 0.5, x + width, top + 0.5);
        let mut left = if is_shifted { x - brick } else { x };
        while left < x + width {
            mortar(left - 0.5, top, left + 0.5, top + brick);
            left += brick * 2.0;
        }
        top += brick;
        is_shifted = !is_shifted;
    }
}

/// The merlons above a wall, an odd number of places so that both corners have one.
/// Gives where each stands and how wide it is.
pub fn battlements(
    canvas: &mut Canvas,
    (x, y): (f64, f64),
    (width, height): (f64, f64),
    palette: &Palette,
) -> Vec<(f64, f64)> {
    let mut places = rounded(width / 38.0).max(5.0) as u32;
    if places.is_multiple_of(2) {
        places += 1;
    }
    let merlon = width / f64::from(places);
    let mut merlons = Vec::new();
    for place in (0..places).step_by(2) {
        let left = x + f64::from(place) * merlon;
        let stone = palette.light_stone;
        bricks(canvas, (left, y), (merlon, height), stone, 12.0);
        merlons.push((left, merlon));
    }
    let walk = ((x - 6.0, y + height), (width + 12.0, 12.0));
    bricks(canvas, walk.0, walk.1, palette.light_stone, 12.0);
    merlons
}

/// The pole and the banner at the top.
pub fn banner(canvas: &mut Canvas, x: f64, foot: f64, color: Ink) {
    let pole = Outline::from(x, foot).line(x, foot - 46.0);
    canvas.stroke(&pole, &pen(3.0), FAINT_TEXT);
    let cloth = Outline::at(x, foot, 1.0)
        .jump(0.0, -46.0)
        .line(34.0, -38.0)
        .line(24.0, -31.0)
        .line(34.0, -24.0)
        .line(0.0, -24.0)
        .closed();
    canvas.fill(&cloth, color);
}

/// A title on its plate, around this point.
pub fn plate(canvas: &mut Canvas, (x, y): (f64, f64), title: &str, background: Ink) {
    let width = (width_of(title, 18.0) + 44.0).max(160.0);
    let plate = Outline::rounded(x - width / 2.0, y - 18.0, width, 36.0, 8.0);
    canvas.fill(&plate, background);
    canvas.stroke(&plate, &pen(2.0), GOLD);
    canvas.write(title, (x, y + 1.0), 18.0, GOLD, Side::Center);
}
