//! The points, the strips and the names every chart is made of.
use std::fmt::Write;

use super::{Name, Slot, WIDTH};
use crate::writing::translated_texts::labeled;

/// The most names written under the chart.
const MOST_NAMES: usize = 8;

/// The middle of the slot `at`, in percent of the width.
pub(super) fn middle(at: usize, count: usize) -> f64 {
    (at as f64 + 0.5) / count.max(1) as f64 * 100.0
}

/// `points` as an SVG `polyline` reads them.
pub(super) fn joined(points: impl Iterator<Item = (f64, f64)>) -> String {
    let mut written = String::new();
    for (x, y) in points {
        let space = if written.is_empty() { "" } else { " " };
        // Writing in a `String` can't fail.
        let _ = write!(written, "{space}{x:.1},{y:.1}");
    }
    written
}

/// `name`, then a line for each of `values`: `Messages : 120`.
pub(super) fn title_of<'a>(name: &str, values: impl Iterator<Item = (&'a str, String)>) -> String {
    let mut title = name.to_owned();
    for (label, value) in values {
        let _ = write!(title, "\n{}", labeled(label, value));
    }
    title
}

/// The strips of `count` values, with nothing drawn in them.
pub(super) fn slots_of(count: usize, title: impl Fn(usize) -> String) -> Vec<Slot> {
    let width = WIDTH / count.max(1) as f64;
    (0..count)
        .map(|at| Slot {
            x: at as f64 * width,
            width,
            title: title(at),
            bar: None,
            href: None,
            is_picked: false,
        })
        .collect()
}

/// Those of `names` that fit under the chart.
pub(super) fn names_under(names: &[String]) -> Vec<Name> {
    let every = names.len().div_ceil(MOST_NAMES).max(1);
    let written = names.iter().enumerate().step_by(every);
    let names = written.map(|(at, name)| Name {
        at: middle(at, names.len()),
        text: name.clone(),
    });
    names.collect()
}
