//! The hashes of a picture made small, 64 bits each: two pictures alike have few bits that
//! differ.
// Bot: imageForensics.ts, `perceptualHash`, `verticalDHash`, `dctOfSmall`.
use std::f64::consts::PI;

use runique::prelude::LazyLock;

/// The side of what the frequencies are taken from.
pub(in crate::content::vision) const SIDE: usize = 32;
/// Only the lowest frequencies tell what a picture looks like.
const KEPT: usize = 8;
/// Below that deviation, the picture is almost plain: its hashes mean nothing.
const FLATTEST: f64 = 6.0;

static WAVES: LazyLock<[[f64; SIDE]; KEPT]> = LazyLock::new(|| {
    std::array::from_fn(|frequency| {
        std::array::from_fn(|at| (((2 * at + 1) * frequency) as f64 * PI / (2 * SIDE) as f64).cos())
    })
});

/// The first answer is the highest bit.
fn hash_of(answers: impl Iterator<Item = bool>) -> u64 {
    answers.fold(0, |hash, is_set| (hash << 1) | u64::from(is_set))
}

/// How many bits differ.
pub(in crate::content::vision) fn distance(one: u64, other: u64) -> u32 {
    (one ^ other).count_ones()
}

/// Each shade of 9 by 8 against the one on its right.
pub(in crate::content::vision) fn across<T: PartialOrd>(small: &[T]) -> u64 {
    let rows = small.as_chunks::<9>().0;
    let pairs = rows.iter().flat_map(|row| row.windows(2));
    hash_of(pairs.map(|pair| pair[0] > pair[1]))
}

/// Each shade of 8 by 9 against the one under it.
pub(in crate::content::vision) fn downwards(small: &[u8]) -> u64 {
    let pairs = small.iter().zip(small.iter().skip(8));
    hash_of(pairs.map(|(above, under)| above > under))
}

/// The lowest frequencies of 32 by 32 against the one in the middle of them all.
pub(in crate::content::vision) struct Frequencies {
    pub hash: u64,
    /// The picture is almost plain.
    pub is_flat: bool,
}

impl Frequencies {
    pub fn of<T: Copy + Into<f64>>(small: &[T]) -> Self {
        let shades: Vec<f64> = small.iter().map(|shade| (*shade).into()).collect();
        let count = shades.len() as f64;
        let mean = shades.iter().sum::<f64>() / count;
        let squares: f64 = shades.iter().map(|shade| shade * shade).sum();
        let deviation = (squares / count - mean * mean).max(0.0).sqrt();

        let rows: Vec<[f64; KEPT]> = shades
            .as_chunks::<SIDE>()
            .0
            .iter()
            .map(|row| WAVES.each_ref().map(|wave| along(row.iter(), wave)))
            .collect();
        let mut found = Vec::with_capacity(KEPT * KEPT);
        for wave in WAVES.iter() {
            for across in 0..KEPT {
                found.push(along(rows.iter().map(|row| &row[across]), wave));
            }
        }
        // The first one is only how bright the picture is.
        let mut sorted = found[1..].to_vec();
        sorted.sort_unstable_by(f64::total_cmp);
        let median = f64::midpoint(sorted[31], sorted[32]);
        Self {
            hash: hash_of(found.iter().map(|frequency| *frequency > median)),
            is_flat: deviation < FLATTEST,
        }
    }
}

fn along<'a>(shades: impl Iterator<Item = &'a f64>, wave: &[f64; SIDE]) -> f64 {
    shades.zip(wave).map(|(shade, wave)| shade * wave).sum()
}
