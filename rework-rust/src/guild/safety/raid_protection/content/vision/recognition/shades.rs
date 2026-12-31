//! What is cut out of a grey picture, and how it is made small enough to be compared. The
//! prints of the catalogue were made with these very sums.
// Bot: imageForensics.ts, `resizeGray`, `trimUniformBorders`, `crop`, `mirror`.
use base_images::Grey;

/// A smaller picture has no border to speak of.
const SMALLEST_TRIMMED: usize = 24;
const SMALLEST_LEFT: usize = 16;
/// Beyond that share of a side, it isn't a border any more.
const MOST_TRIMMED: f64 = 0.4;
/// A border can hide another one.
const MOST_PASSES: usize = 4;

/// The picture in `width` by `height`, each shade the average of what it covers.
pub(in crate::content::vision) fn reduced(grey: &Grey, width: usize, height: usize) -> Vec<u8> {
    let covered = |at: usize, side: usize, drawn: usize| {
        let ratio = side as f64 / drawn as f64;
        let start = (at as f64 * ratio) as usize;
        let end = ((at + 1) as f64 * ratio) as usize;
        start..end.max(start + 1).min(side)
    };
    let columns: Vec<_> = (0..width).map(|x| covered(x, grey.width, width)).collect();
    let mut small = Vec::with_capacity(width * height);
    for y in 0..height {
        let rows = covered(y, grey.height, height);
        for columns in &columns {
            let (mut sum, mut count) = (0, 0);
            for row in rows.clone() {
                let shades = &grey.shades[row * grey.width..][columns.clone()];
                sum += shades
                    .iter()
                    .map(|shade| usize::from(*shade))
                    .sum::<usize>();
                count += shades.len();
            }
            let average = (2 * sum + count) / (2 * count);
            small.push(average as u8);
        }
    }
    small
}

/// From the corner `(left, top)` to just before `(right, bottom)`.
pub(in crate::content::vision) fn cropped(
    grey: &Grey,
    (left, top): (usize, usize),
    (right, bottom): (usize, usize),
) -> Grey {
    let rows = grey.shades.chunks_exact(grey.width);
    let rows = rows.take(bottom).skip(top);
    Grey {
        width: right - left,
        height: bottom - top,
        shades: rows.flat_map(|row| &row[left..right]).copied().collect(),
    }
}

/// The middle of the picture, without the share `inset` of each side.
pub(in crate::content::vision) fn middle(grey: &Grey, inset: f64) -> Grey {
    let x = (grey.width as f64 * inset) as usize;
    let y = (grey.height as f64 * inset) as usize;
    cropped(grey, (x, y), (grey.width - x, grey.height - y))
}

pub(in crate::content::vision) fn mirrored(grey: &Grey) -> Grey {
    let rows = grey.shades.chunks_exact(grey.width);
    Grey {
        width: grey.width,
        height: grey.height,
        shades: rows.flat_map(|row| row.iter().rev()).copied().collect(),
    }
}

/// The picture without its plain borders; `None` when it has none.
pub(in crate::content::vision) fn trimmed(grey: &Grey) -> Option<Grey> {
    let mut kept = trimmed_once(grey)?;
    for _ in 1..MOST_PASSES {
        let Some(smaller) = trimmed_once(&kept) else {
            break;
        };
        kept = smaller;
    }
    Some(kept)
}

fn trimmed_once(grey: &Grey) -> Option<Grey> {
    let (width, height) = (grey.width, grey.height);
    if width < SMALLEST_TRIMMED || height < SMALLEST_TRIMMED {
        return None;
    }
    let row = |y: usize| Line::of(&grey.shades[y * width..][..width], 1);
    let column = |x: usize| Line::of(&grey.shades[x..], width);
    let top = border(height, row);
    let bottom = height - 1 - border(height, |at| row(height - 1 - at));
    let left = border(width, column);
    let right = width - 1 - border(width, |at| column(width - 1 - at));

    let is_too_small = right < left + SMALLEST_LEFT || bottom < top + SMALLEST_LEFT;
    let is_whole = (left, top) == (0, 0) && (right, bottom) == (width - 1, height - 1);
    (!is_too_small && !is_whole).then(|| cropped(grey, (left, top), (right + 1, bottom + 1)))
}

/// How many lines are a border, from the outside in.
fn border(side: usize, line: impl Fn(usize) -> Line) -> usize {
    let most = (side as f64 * MOST_TRIMMED) as usize;
    let outside = line(0).mean;
    let is_border = |at: &usize| {
        let line = line(*at);
        line.deviation < 7.0 && (line.mean - outside).abs() < 14.0
    };
    (0..most).take_while(is_border).count()
}

struct Line {
    mean: f64,
    deviation: f64,
}

impl Line {
    /// One shade every `step`.
    fn of(shades: &[u8], step: usize) -> Self {
        let (mut sum, mut squares, mut count) = (0_u64, 0_u64, 0_u64);
        for shade in shades.iter().step_by(step) {
            let shade = u64::from(*shade);
            sum += shade;
            squares += shade * shade;
            count += 1;
        }
        let mean = sum as f64 / count as f64;
        let variance = squares as f64 / count as f64 - mean * mean;
        Self {
            mean,
            deviation: variance.max(0.0).sqrt(),
        }
    }
}
