//! Whether two pictures are the same one: copied, trimmed, framed, mirrored or zoomed.
// Bot: imageForensics.ts, `compareFingerprints`, `signatureSimilarity`. The thresholds were
// measured there, by scripts/calibrate-vision.ts.
use crate::content::vision::recognition::{
    fingerprint::{CLOSER, CLOSEST, Fingerprint, MIDDLE, MIRRORED, RAW, TRIMMED, View},
    hashes::{SIDE, distance},
};

const MOST_FOR_CERTAIN: f64 = 7.0;
const MOST_FOR_LIKELY: f64 = 12.0;
/// Each hash alone, for a low average not to hide one far off.
const MOST_OF_FREQUENCIES: u32 = 10;
const MOST_OF_OTHERS: u32 = 14;
const MOST_ASPECT_CHANGE: f64 = 1.35;
const LEAST_SIGNATURE: f64 = 0.75;
/// Two pictures that have nothing in common are about this far apart.
const UNRELATED: f64 = 32.0;

/// The views compared, of the picture received then of the known one, when both show as
/// much of it.
const SAME_FRAME: [(usize, usize); 5] = [
    (TRIMMED, TRIMMED),
    (RAW, RAW),
    (TRIMMED, RAW),
    (RAW, TRIMMED),
    (MIRRORED, TRIMMED),
];
/// The same when one of the two was zoomed.
const ZOOMED: [(usize, usize); 9] = [
    (RAW, MIDDLE),
    (RAW, CLOSER),
    (RAW, CLOSEST),
    (MIDDLE, RAW),
    (CLOSER, RAW),
    (CLOSEST, RAW),
    (MIDDLE, CLOSER),
    (CLOSER, MIDDLE),
    (CLOSER, CLOSER),
];

#[derive(Clone, Copy, PartialEq)]
pub struct Likeness {
    /// Otherwise the staff judges.
    pub is_certain: bool,
    /// In bits, 0 for the same picture.
    pub distance: f64,
}

impl Likeness {
    pub const EXACT: Self = Self {
        is_certain: true,
        distance: 0.0,
    };

    /// From 0 to 1, as it is shown.
    pub fn similarity(&self) -> f64 {
        (1.0 - self.distance / UNRELATED).clamp(0.0, 1.0)
    }
}

struct Gap {
    score: f64,
    of_frequencies: u32,
    of_others: u32,
    is_same_frame: bool,
}

impl Gap {
    fn between(one: &View, other: &View, is_same_frame: bool) -> Self {
        let across = distance(one.across, other.across);
        let downwards = distance(one.downwards, other.downwards);
        let of_frequencies = distance(one.frequencies, other.frequencies);
        Self {
            // The frequencies weigh more: they withstand what the others don't.
            score: (f64::from(across + downwards) + f64::from(of_frequencies) * 1.5) / 3.5,
            of_frequencies,
            of_others: across.max(downwards),
            is_same_frame,
        }
    }
}

/// `None` for two different pictures.
pub(in crate::content::vision) fn compare(
    received: &Fingerprint,
    known: &Fingerprint,
) -> Option<Likeness> {
    if received.is_flat || known.is_flat {
        return None;
    }
    let same = SAME_FRAME.iter().map(|pair| (pair, true));
    let zoomed = ZOOMED.iter().map(|pair| (pair, false));
    let gaps = same.chain(zoomed).map(|(&(one, other), is_same_frame)| {
        Gap::between(&received.views[one], &known.views[other], is_same_frame)
    });
    // The first of the closest.
    let closest = gaps.reduce(|best, gap| if gap.score < best.score { gap } else { best })?;
    if closest.score > MOST_FOR_LIKELY {
        return None;
    }
    let is_coherent = closest.of_frequencies <= MOST_OF_FREQUENCIES
        && closest.of_others <= MOST_OF_OTHERS
        && (!closest.is_same_frame || have_same_shape(received, known));
    Some(Likeness {
        is_certain: closest.score <= MOST_FOR_CERTAIN
            && is_coherent
            && are_the_same_shades(received, known),
        distance: closest.score,
    })
}

fn have_same_shape(one: &Fingerprint, other: &Fingerprint) -> bool {
    one.aspect.max(other.aspect) / one.aspect.min(other.aspect) < MOST_ASPECT_CHANGE
}

/// The hashes only see how a picture is laid out: its shades prove the copy. Without them,
/// the staff judges.
fn are_the_same_shades(one: &Fingerprint, other: &Fingerprint) -> bool {
    match (&one.signature, &other.signature) {
        (Some(one), Some(other)) => correlation(one, other) >= LEAST_SIGNATURE,
        _ => false,
    }
}

/// From -1 to 1, the best with one shade of shift at the most: two copies aren't always
/// trimmed at the very same place.
fn correlation(one: &[u8], other: &[u8]) -> f64 {
    let shifts = [(0, 1), (0, 0), (1, 0)];
    let all = shifts.iter().flat_map(|y| shifts.map(|x| (*y, x)));
    all.filter_map(|(y, x)| correlation_shifted(one, other, y, x))
        .fold(-1.0, f64::max)
}

/// `y` and `x` tell where each of the two starts. `None` when one is plain.
fn correlation_shifted(
    one: &[u8],
    other: &[u8],
    y: (usize, usize),
    x: (usize, usize),
) -> Option<f64> {
    let rows = SIDE - y.0.max(y.1);
    let columns = SIDE - x.0.max(x.1);
    let mut sums = [0_u32; 5];
    for at in 0..rows {
        let row_of_one = &one[(y.0 + at) * SIDE + x.0..][..columns];
        let row_of_other = &other[(y.1 + at) * SIDE + x.1..][..columns];
        for (a, b) in row_of_one.iter().zip(row_of_other) {
            let (a, b) = (u32::from(*a), u32::from(*b));
            for (sum, more) in sums.iter_mut().zip([a, b, a * a, b * b, a * b]) {
                *sum += more;
            }
        }
    }
    let count = (rows * columns) as f64;
    let [a, b, aa, bb, ab] = sums.map(f64::from);
    let (of_one, of_other) = (aa - a * a / count, bb - b * b / count);
    (of_one > 0.0 && of_other > 0.0).then(|| (ab - a * b / count) / (of_one * of_other).sqrt())
}
