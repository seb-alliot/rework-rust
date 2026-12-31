//! A picture in shades of grey, made smaller as the canvas of the TypeScript bot does: four
//! pixels around each place, whatever the reduction. A better one would give other
//! fingerprints than those already kept.
use image::{DynamicImage, GenericImageView};

/// Row by row, 0 for black.
pub struct Grey {
    pub width: usize,
    pub height: usize,
    pub shades: Vec<u8>,
}

/// The two pixels a place falls between, and how close it is to the second.
struct Between {
    before: u32,
    after: u32,
    share: f64,
}

/// Red, green, blue and opacity, the first three as seen through the last.
type Seen = [f64; 4];

impl Grey {
    pub(crate) fn of(image: &DynamicImage, widest: u32) -> Self {
        let scale = (f64::from(widest) / f64::from(image.width())).min(1.0);
        let scaled = |side: u32| ((f64::from(side) * scale).round() as u32).max(1);
        let columns = places(image.width(), scaled(image.width()));
        let rows = places(image.height(), scaled(image.height()));
        let mut shades = Vec::with_capacity(columns.len() * rows.len());
        for row in &rows {
            for column in &columns {
                let [above, under] = [row.before, row.after].map(|y| {
                    let left = seen(image, column.before, y);
                    mixed(left, seen(image, column.after, y), column.share)
                });
                shades.push(shade(mixed(above, under, row.share)));
            }
        }
        Self {
            width: columns.len(),
            height: rows.len(),
            shades,
        }
    }
}

/// Where each pixel of a side drawn smaller falls on the side of the picture.
fn places(side: u32, drawn: u32) -> Vec<Between> {
    let step = f64::from(side) / f64::from(drawn);
    let within = |place: f64| place.clamp(0.0, f64::from(side - 1)) as u32;
    let places = (0..drawn).map(|at| {
        let place = (f64::from(at) + 0.5) * step - 0.5;
        let before = place.floor();
        Between {
            before: within(before),
            after: within(before + 1.0),
            share: place - before,
        }
    });
    places.collect()
}

fn seen(image: &DynamicImage, x: u32, y: u32) -> Seen {
    let [red, green, blue, alpha] = image.get_pixel(x, y).0.map(u32::from);
    let through = |colour: u32| f64::from((colour * alpha + 127) / 255);
    [
        through(red),
        through(green),
        through(blue),
        f64::from(alpha),
    ]
}

fn mixed(one: Seen, other: Seen, share: f64) -> Seen {
    std::array::from_fn(|at| one[at] + (other[at] - one[at]) * share)
}

/// How bright the colour looks, as in the Rec. 601. The canvas keeps whole numbers: without
/// it, what is barely visible would have another colour.
fn shade(colour: Seen) -> u8 {
    let [red, green, blue, alpha] = colour.map(f64::round);
    if alpha <= 0.0 {
        return 0;
    }
    let whole = |colour: f64| (colour * 255.0 / alpha + 0.5).min(255.0) as u32;
    ((whole(red) * 77 + whole(green) * 151 + whole(blue) * 28) >> 8) as u8
}
