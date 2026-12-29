//! How alike two series of numbers, or two sets, are.
use std::hash::Hash;

use runique::prelude::*;

/// Pearson's: 1 when they rise and fall together, 0 without any link or for a flat one.
pub(super) fn correlation(first: &[f64], second: &[f64]) -> f64 {
    let count = first.len().min(second.len());
    if count == 0 {
        return 0.0;
    }
    let mean = |values: &[f64]| values[..count].iter().sum::<f64>() / count as f64;
    let (mean_first, mean_second) = (mean(first), mean(second));
    let (mut both, mut of_first, mut of_second) = (0.0, 0.0, 0.0);
    for (a, b) in first.iter().zip(second) {
        let (a, b) = (a - mean_first, b - mean_second);
        both += a * b;
        of_first += a * a;
        of_second += b * b;
    }
    if of_first == 0.0 || of_second == 0.0 {
        return 0.0;
    }
    both / (of_first.sqrt() * of_second.sqrt())
}

/// The cosine of the angle between them.
pub(super) fn cosine(first: &[f64], second: &[f64]) -> f64 {
    let product = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f64>();
    let sizes = product(first, first).sqrt() * product(second, second).sqrt();
    if sizes == 0.0 {
        return 0.0;
    }
    product(first, second) / sizes
}

/// Jaccard's: what they have in common out of all they hold.
pub(super) fn shared_part<T: Eq + Hash>(first: &HashSet<T>, second: &HashSet<T>) -> f64 {
    let common = first.intersection(second).count();
    let all = first.len() + second.len() - common;
    if all == 0 {
        return 0.0;
    }
    common as f64 / all as f64
}
