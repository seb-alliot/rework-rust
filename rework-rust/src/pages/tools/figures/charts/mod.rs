//! Curves or bars over time, drawn by `components/analytics/series_chart.html`
//! from the points worked out here.
mod chart_kinds;
mod sparkline;

use std::fmt::Write;

use runique::prelude::Serialize;

use crate::writing::translated_texts::labeled;

pub use chart_kinds::{grouped, lines, stacked};
pub use sparkline::{moving_average, spark, spark_within};

/// The chart's own units: the template stretches them to the width it has.
const WIDTH: f64 = 1000.0;

const HEIGHT: f64 = 100.0;

/// Kept free above and under the curves.
const MARGIN: f64 = 6.0;

/// What a bar takes of its slot.
const BAR_SHARE: f64 = 0.6;

/// The most names written under the chart.
const MOST_NAMES: usize = 8;

/// What to draw. Every list goes along `names`, one value for each.
pub struct Plot<'a> {
    pub color: &'static str,
    /// What each value is about, a day or an hour.
    pub names: Vec<String>,
    pub series: Vec<Series>,
    /// The lowest and highest likely values.
    pub range: Option<[Vec<Option<f64>>; 2]>,
    /// The first series as bars.
    pub has_bars: bool,
    pub written: &'a dyn Fn(f64) -> String,
}

pub struct Series {
    pub label: String,
    pub kind: Kind,
    pub values: Vec<Option<f64>>,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Main,
    /// Behind its own average.
    Faded,
    Projected,
    /// The period before.
    Previous,
}

#[derive(Serialize)]
pub struct Chart {
    label: String,
    color: &'static str,
    curves: Vec<Curve>,
    /// The outline of the likely values.
    range: Option<String>,
    /// Values piled up, each layer over the one before.
    areas: Vec<Area>,
    /// Curves of their own colours, side by side.
    lines: Vec<Area>,
    /// The same as bars, one beside the other for each value.
    bars: Vec<ColoredBar>,
    pub slots: Vec<Slot>,
    pub marks: Vec<Mark>,
    names: Vec<Name>,
    highest: String,
}

#[derive(Serialize)]
struct Curve {
    label: String,
    kind: Kind,
    /// As an SVG `polyline` reads them; empty for bars.
    points: String,
}

#[derive(Serialize)]
struct Area {
    label: String,
    color: &'static str,
    points: String,
}

/// A layer of a stacked chart: what one channel or category adds.
pub struct Layer {
    pub label: String,
    pub color: &'static str,
    pub values: Vec<f64>,
}

/// The strip of a value, which says what it is when pointed at.
#[derive(Serialize)]
pub struct Slot {
    x: f64,
    width: f64,
    title: String,
    bar: Option<Bar>,
    /// Where picking it leads.
    pub href: Option<String>,
    pub is_picked: bool,
}

#[derive(Serialize)]
struct Bar {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

#[derive(Serialize)]
struct ColoredBar {
    color: &'static str,
    #[serde(flatten)]
    bar: Bar,
}

/// A triangle above a value.
#[derive(Serialize)]
pub struct Mark {
    /// In percent of the width.
    at: f64,
    tone: &'static str,
    title: String,
}

#[derive(Serialize)]
struct Name {
    at: f64,
    text: String,
}

/// From a value to its height in the chart.
struct Scale {
    lowest: f64,
    highest: f64,
}

impl Plot<'_> {
    pub fn draw(self) -> Chart {
        let scale = Scale::around(self.values());
        let slot = WIDTH / self.names.len().max(1) as f64;
        // `None` holds no point: the curve goes on to the next one.
        let point = |(at, value): (usize, &Option<f64>)| {
            value.map(|value| ((at as f64 + 0.5) * slot, scale.y(value)))
        };
        let range = self.range.as_ref().map(|[low, high]| {
            let above = high.iter().enumerate().filter_map(point);
            joined(above.chain(low.iter().enumerate().rev().filter_map(point)))
        });
        let mut slots = slots_of(self.names.len(), |at| self.title(at));
        for (at, strip) in slots.iter_mut().enumerate() {
            strip.bar = self.bar(at, slot, &scale);
        }
        let first = self.series.first();
        Chart {
            label: first.map(|series| series.label.clone()).unwrap_or_default(),
            color: self.color,
            range,
            areas: Vec::new(),
            lines: Vec::new(),
            bars: Vec::new(),
            highest: (self.written)(scale.highest),
            slots,
            marks: Vec::new(),
            names: names_under(&self.names),
            curves: self
                .series
                .into_iter()
                .enumerate()
                .map(|(at, series)| Curve {
                    label: series.label,
                    kind: series.kind,
                    points: if at == 0 && self.has_bars {
                        String::new()
                    } else {
                        joined(series.values.iter().enumerate().filter_map(point))
                    },
                })
                .collect(),
        }
    }

    fn values(&self) -> impl Iterator<Item = f64> + '_ {
        let series = self.series.iter().map(|series| &series.values);
        series
            .chain(self.range.iter().flatten())
            .flatten()
            .filter_map(|value| *value)
    }

    /// `21/12`, then a line for each series: `Messages : 120`.
    fn title(&self, at: usize) -> String {
        let values = self.series.iter().filter_map(|series| {
            let value = series.values.get(at).copied().flatten()?;
            Some((series.label.as_str(), (self.written)(value)))
        });
        title_of(&self.names[at], values)
    }

    fn bar(&self, at: usize, slot: f64, scale: &Scale) -> Option<Bar> {
        let value = self.series.first().filter(|_| self.has_bars)?.values[at]?;
        let y = scale.y(value);
        Some(Bar {
            x: (at as f64 + (1.0 - BAR_SHARE) / 2.0) * slot,
            y,
            width: slot * BAR_SHARE,
            height: scale.y(0.0) - y,
        })
    }
}

impl Chart {
    /// Marks the value `at`; `tone` is `up` or `down`.
    pub fn mark(&mut self, at: usize, tone: &'static str, title: String) {
        let at = middle(at, self.slots.len());
        self.marks.push(Mark { at, tone, title });
    }
}

impl Scale {
    /// Zero is always in the frame: a small change doesn't look like a cliff.
    fn around(values: impl Iterator<Item = f64>) -> Self {
        let (lowest, highest) = values.fold((0.0_f64, 0.0_f64), |(low, high), value| {
            (low.min(value), high.max(value))
        });
        Self {
            lowest,
            highest: if highest > lowest {
                highest
            } else {
                lowest + 1.0
            },
        }
    }

    fn y(&self, value: f64) -> f64 {
        let share = (value - self.lowest) / (self.highest - self.lowest);
        HEIGHT - MARGIN - share * (HEIGHT - 2.0 * MARGIN)
    }
}

/// The middle of the slot `at`, in percent of the width.
fn middle(at: usize, count: usize) -> f64 {
    (at as f64 + 0.5) / count.max(1) as f64 * 100.0
}

/// `points` as an SVG `polyline` reads them.
fn joined(points: impl Iterator<Item = (f64, f64)>) -> String {
    let mut written = String::new();
    for (x, y) in points {
        let space = if written.is_empty() { "" } else { " " };
        // Writing in a `String` can't fail.
        let _ = write!(written, "{space}{x:.1},{y:.1}");
    }
    written
}

/// `name`, then a line for each of `values`: `Messages : 120`.
fn title_of<'a>(name: &str, values: impl Iterator<Item = (&'a str, String)>) -> String {
    let mut title = name.to_owned();
    for (label, value) in values {
        let _ = write!(title, "\n{}", labeled(label, value));
    }
    title
}

/// The strips of `count` values, with nothing drawn in them.
fn slots_of(count: usize, title: impl Fn(usize) -> String) -> Vec<Slot> {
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
fn names_under(names: &[String]) -> Vec<Name> {
    let every = names.len().div_ceil(MOST_NAMES).max(1);
    let written = names.iter().enumerate().step_by(every);
    let names = written.map(|(at, name)| Name {
        at: middle(at, names.len()),
        text: name.clone(),
    });
    names.collect()
}
