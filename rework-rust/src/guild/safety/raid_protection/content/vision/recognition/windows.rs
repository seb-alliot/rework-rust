//! A known picture shown inside another one, as in the capture of a message: windows of
//! several sizes go over the picture received, each hashed as a whole one.
// Bot: imageForensics.ts, `computeWindowHashes`, `compareWindows`, `windowShapesFor`.
use crate::content::vision::recognition::{
    comparison::Likeness,
    fingerprint::{Fingerprint, RAW, TRIMMED, View},
    hashes::{Frequencies, SIDE, across, distance},
};
use base_images::Grey;

/// The share of the picture the windows take.
const SCALES: [f64; 4] = [0.45, 0.6, 0.75, 0.9];
/// Windows of a picture, whatever their shape and size.
const MOST_WINDOWS: f64 = 900.0;
const MOST_SHAPES: usize = 3;
/// Two shapes closer than this are the same.
const SAME_SHAPE: f64 = 1.12;
const SMALLEST_PICTURE: usize = 64;
const SMALLEST_WINDOW: usize = 32;
/// Between two windows, the share of one.
const STEP: f64 = 0.04;

/// More windows make more coincidences: closer than for two whole pictures.
const MOST_FOR_LIKELY: f64 = 9.0;
const MOST_OF_FREQUENCIES: u32 = 7;
const MOST_ACROSS: u32 = 12;
const MOST_ASPECT_CHANGE: f64 = 1.3;

pub(in crate::content::vision) struct Window {
    across: u64,
    frequencies: u64,
    aspect: f64,
}

/// The shapes most of the pictures have, `most` of them.
pub(in crate::content::vision) fn shapes_of(
    aspects: impl Iterator<Item = f64>,
    most: usize,
) -> Vec<f64> {
    let mut found: Vec<(i32, usize)> = Vec::new();
    for aspect in aspects {
        let shape = (aspect.ln() / SAME_SHAPE.ln() + 0.5).floor() as i32;
        match found.iter_mut().find(|(known, _)| *known == shape) {
            Some((_, count)) => *count += 1,
            None => found.push((shape, 1)),
        }
    }
    found.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    let shapes = found.iter().take(most);
    shapes.map(|(shape, _)| SAME_SHAPE.powi(*shape)).collect()
}

/// The windows of `grey`, of its own shape and of those looked for.
pub(in crate::content::vision) fn windows_of(grey: &Grey, looked_for: &[f64]) -> Vec<Window> {
    if grey.width < SMALLEST_PICTURE || grey.height < SMALLEST_PICTURE {
        return Vec::new();
    }
    let sums = Sums::of(grey);
    let mut shapes = vec![grey.width as f64 / grey.height as f64];
    for shape in looked_for {
        let is_new = |known: &f64| known.max(*shape) / known.min(*shape) > SAME_SHAPE;
        if shapes.len() < MOST_SHAPES && shapes.iter().all(is_new) {
            shapes.push(*shape);
        }
    }
    let most = MOST_WINDOWS / (shapes.len() * SCALES.len()) as f64;
    let mut windows = Vec::new();
    for shape in shapes {
        let widest = (grey.width as f64).min(grey.height as f64 * shape);
        for scale in SCALES {
            let width = (widest * scale) as usize;
            let height = (width as f64 / shape) as usize;
            if width >= SMALLEST_WINDOW && height >= SMALLEST_WINDOW {
                add_windows(&mut windows, &sums, (width, height), most);
            }
        }
    }
    windows
}

/// Adds the windows of a size, all over the picture.
fn add_windows(windows: &mut Vec<Window>, sums: &Sums, (width, height): (usize, usize), most: f64) {
    let (free_x, free_y) = (sums.width - width, sums.height - height);
    let (mut columns, mut rows) = (positions(free_x, width), positions(free_y, height));
    let count = (columns * rows) as f64;
    if count > most {
        let factor = (most / count).sqrt();
        let fewer = |positions: usize| {
            let fewer = (positions as f64 * factor).round() as usize;
            fewer.max(positions.min(2))
        };
        (columns, rows) = (fewer(columns), fewer(rows));
    }
    for y in spread(free_y, rows) {
        for x in spread(free_x, columns) {
            let place = (x, y, width, height);
            let frequencies = Frequencies::of(&sums.reduced(place, SIDE, SIDE));
            if !frequencies.is_flat {
                windows.push(Window {
                    across: across(&sums.reduced(place, 9, 8)),
                    frequencies: frequencies.hash,
                    aspect: width as f64 / height as f64,
                });
            }
        }
    }
}

/// How many windows of `size` go along a side with `free` shades left. The step follows the
/// window: over a very high capture, it would otherwise jump over the picture looked for.
fn positions(free: usize, size: usize) -> usize {
    if free == 0 {
        return 1;
    }
    let steps = (free as f64 / (size as f64 * STEP).max(1.0)).ceil() as usize;
    (steps + 1).max(3)
}

fn spread(free: usize, count: usize) -> impl Iterator<Item = usize> {
    let count = if free == 0 { 1 } else { count.max(1) };
    let gaps = (count - 1).max(1) as f64;
    (0..count).map(move |at| ((free * at) as f64 / gaps).round() as usize)
}

/// How much shade there is above and on the left of each place: any window is then reduced
/// at the same cost.
struct Sums {
    width: usize,
    height: usize,
    /// One more than the picture on each side, for the zeros.
    sums: Vec<u64>,
}

impl Sums {
    fn of(grey: &Grey) -> Self {
        let line = grey.width + 1;
        let mut sums = vec![0; line * (grey.height + 1)];
        for (y, row) in grey.shades.chunks_exact(grey.width).enumerate() {
            let mut of_row = 0;
            for (x, shade) in row.iter().enumerate() {
                of_row += u64::from(*shade);
                sums[(y + 1) * line + x + 1] = sums[y * line + x + 1] + of_row;
            }
        }
        Self {
            width: grey.width,
            height: grey.height,
            sums,
        }
    }

    fn reduced(
        &self,
        (x, y, width, height): (usize, usize, usize, usize),
        columns: usize,
        rows: usize,
    ) -> Vec<f64> {
        let line = self.width + 1;
        let ends = |from: usize, side: usize, at: usize, count: usize| {
            let start = from + at * side / count;
            (start, (from + (at + 1) * side / count).max(start + 1))
        };
        let mut small = Vec::with_capacity(columns * rows);
        for row in 0..rows {
            let (top, bottom) = ends(y, height, row, rows);
            for column in 0..columns {
                let (left, right) = ends(x, width, column, columns);
                let sum = |x: usize, y: usize| self.sums[y * line + x];
                let shade =
                    sum(right, bottom) + sum(left, top) - sum(right, top) - sum(left, bottom);
                small.push(shade as f64 / ((right - left) * (bottom - top)) as f64);
            }
        }
        small
    }
}

/// The closest window; never certain. `None` when the known picture isn't there.
pub(in crate::content::vision) fn find(
    windows: &[Window],
    known: &Fingerprint,
) -> Option<Likeness> {
    if known.is_flat {
        return None;
    }
    let has_shape = |window: &&Window| {
        let is_close = |aspect: f64| {
            aspect.max(window.aspect) / aspect.min(window.aspect) <= MOST_ASPECT_CHANGE
        };
        is_close(known.aspect) || is_close(known.raw_aspect)
    };
    let views = [&known.views[RAW], &known.views[TRIMMED]];
    let pairs = windows.iter().filter(has_shape);
    let gaps = pairs.flat_map(|window| views.into_iter().filter_map(move |view| gap(window, view)));
    // The first of the closest.
    let closest = gaps.reduce(|best, gap| if gap.0 < best.0 { gap } else { best });
    let (score, of_across) = closest?;
    (of_across <= MOST_ACROSS && score <= MOST_FOR_LIKELY).then_some(Likeness {
        is_certain: false,
        distance: score,
    })
}

/// The average of the bits that differ, and those of the first hash.
fn gap(window: &Window, view: &View) -> Option<(f64, u32)> {
    let frequencies = distance(window.frequencies, view.frequencies);
    if frequencies > MOST_OF_FREQUENCIES {
        return None;
    }
    let across = distance(window.across, view.across);
    let score = (f64::from(across) + f64::from(frequencies) * 1.5) / 2.5;
    Some((score, across))
}
