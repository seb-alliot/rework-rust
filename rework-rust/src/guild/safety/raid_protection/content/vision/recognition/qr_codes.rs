//! Whether a picture shows a QR code: its three marks in a right angle. What it says isn't
//! read.
// Bot: imageForensics.ts, `detectQrCode`.
use base_images::Grey;

const SMALLEST: usize = 40;
/// A mark crossed by a line: dark, light, dark, light, dark.
type Bands = [usize; 5];

/// The same mark, seen on several lines.
struct Mark {
    x: f64,
    /// Its first line and its last one.
    top: f64,
    y: f64,
    size: f64,
    lines: u32,
}

impl Mark {
    fn middle(&self) -> f64 {
        f64::midpoint(self.top, self.y)
    }

    fn far_from(&self, other: &Self) -> f64 {
        (self.x - other.x).hypot(self.middle() - other.middle())
    }
}

pub(in crate::content::vision) fn has_one(grey: &Grey) -> bool {
    if grey.width < SMALLEST || grey.height < SMALLEST {
        return false;
    }
    let darkest = darkest_of(&grey.shades);
    let mut marks: Vec<Mark> = Vec::new();
    // A mark is higher than two lines.
    let lines = grey.shades.chunks_exact(grey.width).enumerate().step_by(2);
    for (y, line) in lines {
        for (x, size) in marks_of(line, darkest) {
            add(&mut marks, x, y as f64, size);
        }
    }
    marks.retain(|mark| mark.lines >= 3 && is_crossed_from_above(mark, grey, darkest));
    marks.iter().any(|corner| is_corner(corner, &marks))
}

/// Otsu's threshold, the last shade of the dark ones.
fn darkest_of(shades: &[u8]) -> u8 {
    let mut counts = [0_u32; 256];
    for shade in shades {
        counts[usize::from(*shade)] += 1;
    }
    let total = shades.len() as f64;
    let weighed = (0_u8..=255).zip(counts.map(f64::from));
    let sum: f64 = weighed
        .clone()
        .map(|(shade, count)| f64::from(shade) * count)
        .sum();

    let (mut dark_sum, mut dark) = (0.0, 0.0);
    let (mut widest, mut threshold) = (-1.0, 128);
    for (shade, count) in weighed {
        dark += count;
        if dark == 0.0 {
            continue;
        }
        let light = total - dark;
        if light == 0.0 {
            break;
        }
        dark_sum += f64::from(shade) * count;
        let gap = dark_sum / dark - (sum - dark_sum) / light;
        let variance = dark * light * (gap * gap);
        if variance > widest {
            (widest, threshold) = (variance, shade);
        }
    }
    threshold
}

/// Whether the bands are those of a mark, 1:1:3:1:1. Loose: a photo bends them.
fn is_mark(bands: &Bands) -> bool {
    let total: usize = bands.iter().sum();
    let module = total as f64 / 7.0;
    let is_close = |(band, modules): (&usize, f64)| {
        (module * modules - *band as f64).abs() < module * 0.6 * modules
    };
    total >= 7 && bands.iter().zip([1.0, 1.0, 3.0, 1.0, 1.0]).all(is_close)
}

/// The marks a line crosses: their middle and their size.
fn marks_of(line: &[u8], darkest: u8) -> Vec<(f64, f64)> {
    let mut found = Vec::new();
    let mut bands: Bands = [0; 5];
    let mut band = 0;
    let mut end_at = |bands: &Bands, end: usize| {
        if is_mark(bands) {
            let size = bands.iter().sum::<usize>() as f64;
            found.push((end as f64 - size / 2.0, size));
        }
    };
    for (x, shade) in line.iter().enumerate() {
        let is_dark = *shade <= darkest;
        if is_dark == (band % 2 == 0) {
            bands[band] += 1;
        } else if band == 4 {
            end_at(&bands, x);
            // The next mark may start with the end of this one.
            bands = [bands[2], bands[3], bands[4], 1, 0];
            band = 3;
        } else {
            band += 1;
            bands[band] = 1;
        }
    }
    if band == 4 {
        end_at(&bands, line.len());
    }
    found
}

fn add(marks: &mut Vec<Mark>, x: f64, y: f64, size: f64) {
    let is_same = |mark: &&mut Mark| {
        (mark.x - x).abs() < size / 2.0
            && (mark.y - y).abs() < size * 1.5
            && (mark.size - size).abs() < size / 2.0
    };
    if let Some(mark) = marks.iter_mut().find(is_same) {
        let lines = f64::from(mark.lines);
        mark.x = (mark.x * lines + x) / (lines + 1.0);
        mark.y = y;
        mark.lines += 1;
    } else {
        marks.push(Mark {
            x,
            top: y,
            y,
            size,
            lines: 1,
        });
    }
}

/// A line of text has the bands of a mark too, but only from left to right.
fn is_crossed_from_above(mark: &Mark, grey: &Grey, darkest: u8) -> bool {
    let x = (mark.x.round().max(0.0) as usize).min(grey.width - 1);
    let y = (mark.middle().round() as usize).min(grey.height - 1);
    let is_dark = |y: usize| grey.shades[y * grey.width + x] <= darkest;
    if !is_dark(y) {
        return false;
    }
    let above = bands_along((0..=y).rev().map(is_dark));
    let under = bands_along((y + 1..grey.height).map(is_dark));
    let bands = [above[2], above[1], above[0] + under[0], under[1], under[2]];
    let total = bands.iter().sum::<usize>() as f64;
    is_mark(&bands) && (total - mark.size).abs() < mark.size / 2.0
}

/// The lengths of a dark band, of a light one, then of a dark one.
fn bands_along(shades: impl Iterator<Item = bool>) -> [usize; 3] {
    let mut shades = shades.peekable();
    [true, false, true].map(|is_dark| {
        let mut length = 0;
        while shades.next_if_eq(&is_dark).is_some() {
            length += 1;
        }
        length
    })
}

/// Whether two other marks of the same size make a right angle with this one, as far away
/// from it.
fn is_corner(corner: &Mark, marks: &[Mark]) -> bool {
    let others = || marks.iter().filter(|mark| !std::ptr::eq(*mark, corner));
    others().any(|one| {
        others().any(|other| {
            let sizes = [corner.size, one.size, other.size];
            let largest = sizes.into_iter().fold(0.0, f64::max);
            let smallest = sizes.into_iter().fold(f64::INFINITY, f64::min);
            let (to_one, to_other) = (corner.far_from(one), corner.far_from(other));
            let across = one.far_from(other);
            !std::ptr::eq(one, other)
                && largest <= smallest * 1.4
                && to_one > corner.size * 1.5
                && (to_one - to_other).abs() < to_one * 0.2
                && (across - to_one * std::f64::consts::SQRT_2).abs() < to_one * 0.25
        })
    })
}
