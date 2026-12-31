//! What a room shows besides its sign.
use guild_rpg::tower::choices::RoomKind;

use super::{
    marks::flame,
    palettes::{RED, color_of},
    signs::sign,
};
use crate::drawing::{Canvas, Halo, Ink, Outline, pen, soft_pen, straight_shade};

const BONE: Ink = Ink::of(0xe2e8f0);

/// How a room is shown before it is entered: nothing gives away those that hide an
/// opponent.
pub const fn looks_like(kind: RoomKind) -> RoomKind {
    match kind {
        RoomKind::Mimic => RoomKind::Chest,
        RoomKind::Ambush | RoomKind::Wanderer => RoomKind::Empty,
        _ => kind,
    }
}

/// The square of a room, its corners more or less round.
pub fn square((x, y): (f64, f64), size: f64, radius: f64) -> Outline {
    Outline::rounded(x, y, size, size, radius)
}

/// The square `margin` around another one.
pub fn around((x, y): (f64, f64), size: f64, margin: f64, radius: f64) -> Outline {
    square((x - margin, y - margin), size + margin * 2.0, radius)
}

/// The floor of a room and its edge, in the colour of what it holds.
pub fn tinted(canvas: &mut Canvas, square: &Outline, kind: RoomKind, width: f64, is_done: bool) {
    let ink = color_of(kind);
    let (inside, edge) = match (is_done, kind) {
        (true, _) => (0.12, 0.35),
        (false, RoomKind::Empty) => (0.14, 0.9),
        (false, _) => (0.3, 0.9),
    };
    canvas.opacity = inside;
    canvas.fill(square, ink);
    canvas.opacity = edge;
    canvas.stroke(square, &pen(width), ink);
    canvas.opacity = 1.0;
}

/// The sign of a room, around its middle. A guardian waits behind its door: only its
/// shape is seen, its crown, `crown` wide, on its head.
pub fn held(canvas: &mut Canvas, kind: RoomKind, (x, y): (f64, f64), size: f64, crown: f64) {
    let ink = color_of(kind);
    if kind == RoomKind::Boss {
        guardian(canvas, (x, y), size);
        sign(canvas, kind, (x, y - size * 0.24), size * crown, ink);
        return;
    }
    canvas.opacity = if kind == RoomKind::Empty { 0.5 } else { 1.0 };
    sign(canvas, kind, (x, y), size * 0.55, ink);
    canvas.opacity = 1.0;
}

/// A room that burns: a light and flames along its foot.
pub fn fire(canvas: &mut Canvas, (x, y): (f64, f64), size: f64) {
    const FLAMES: u32 = 4;
    let glow = Ink::of(0xf97316);
    let inks = [(0.0, glow.faded(0.45)), (1.0, glow.faded(0.0))];
    let shade = straight_shade((0.0, y + size), (0.0, y), &inks);
    canvas.fill(&square((x, y), size, 7.0), shade);
    let width = size / f64::from(FLAMES);
    for place in 0..FLAMES {
        let foot = (x + width * (f64::from(place) + 0.5), y + size - 2.0);
        let height = size * if place % 2 == 0 { 0.3 } else { 0.22 };
        flame(canvas, foot, width, height, RED.faded(0.85));
        let heart = Ink::of(0xfde047).faded(0.9);
        flame(canvas, foot, width * 0.55, height * 0.65, heart);
    }
}

/// What is left in a room once done. `false` when it leaves nothing.
pub fn trace(canvas: &mut Canvas, kind: RoomKind, (x, y): (f64, f64), size: f64) -> bool {
    use RoomKind::*;
    let half = size / 2.0;
    let ink = color_of(kind);
    let shape = || Outline::at(x, y, half);
    match kind {
        // Three scratches, and a bone that fell there.
        Monster | Elite | Trial | Prisoner | Seal | Boss => {
            let claw = soft_pen((half * 0.14).max(2.0));
            for shift in [-0.35, 0.0, 0.35] {
                let scratch = shape().jump(shift - 0.25, -0.6).line(shift + 0.25, 0.3);
                canvas.stroke(&scratch, &claw, ink.faded(0.55));
            }
            let bone = shape().jump(-0.45, 0.65).line(0.35, 0.5);
            let width = (half * 0.1).max(1.5);
            canvas.stroke(&bone, &soft_pen(width), BONE.faded(0.55));
        }
        // Open and empty.
        Chest => {
            let line = soft_pen((half * 0.1).max(1.5));
            let chest = shape().rectangle((-0.75, -0.05), (1.5, 0.65));
            canvas.stroke(&chest, &line, ink.faded(0.6));
            let lid = shape()
                .jump(-0.75, -0.05)
                .line(-0.55, -0.7)
                .line(0.95, -0.7)
                .line(0.75, -0.05);
            canvas.stroke(&lid, &line, ink.faded(0.6));
        }
        // Ashes and a little smoke.
        Campfire => {
            let ashes = shape().oval((0.0, 0.5), (0.7, 0.25), 0.0);
            canvas.fill(&ashes, Ink::of(0x94a3b8).faded(0.55));
            let smoke = shape()
                .jump(0.0, 0.3)
                .bend((-0.4, 0.0), (0.4, -0.3), 0.0, -0.75);
            let line = soft_pen((half * 0.1).max(1.5));
            canvas.stroke(&smoke, &line, Ink::of(0xcbd5e1).faded(0.45));
        }
        _ => return false,
    }
    true
}

/// The horned shape of a guardian, its eyes glowing.
fn guardian(canvas: &mut Canvas, (x, y): (f64, f64), size: f64) {
    let shadow = Ink::of(0x000000).faded(0.55);
    let shape = || Outline::at(x, y, size / 2.0);
    let shoulders = shape()
        .jump(-0.8, 0.85)
        .curve((-0.75, 0.2), -0.3, 0.12)
        .line(0.3, 0.12)
        .curve((0.75, 0.2), 0.8, 0.85)
        .closed();
    canvas.fill(&shoulders, shadow);
    canvas.fill(&shape().disc(0.0, -0.05, 0.27), shadow);
    for side in [-1.0, 1.0] {
        let horn = shape()
            .jump(side * 0.18, -0.25)
            .curve((side * 0.5, -0.35), side * 0.45, -0.62)
            .line(side * 0.3, -0.2)
            .closed();
        canvas.fill(&horn, shadow);
    }
    canvas.halo = Some(Halo {
        ink: RED,
        blur: 8.0,
    });
    for side in [-1.0, 1.0] {
        let eye = shape().oval((side * 0.11, -0.04), (0.06, 0.035), 0.0);
        canvas.fill(&eye, Ink::of(0xf87171));
    }
    canvas.halo = None;
}
