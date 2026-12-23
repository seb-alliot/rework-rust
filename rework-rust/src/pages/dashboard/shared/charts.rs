//! Curves or bars over time, drawn by `components/analytics/series_chart.html`
//! from the points worked out here.
use runique::prelude::Serialize;

/// The chart's own units: the template stretches them to the width it has.
const WIDTH: f64 = 1000.0;
const HEIGHT: f64 = 100.0;
/// Kept free above and under the curves.
const MARGIN: f64 = 6.0;
/// What a bar takes of its slot.
const BAR_SHARE: f64 = 0.6;
/// The most names written under the chart.
const MOST_NAMES: usize = 8;

/// The size of a small curve, as `components/analytics/sparkline.html` draws it.
const SPARK_WIDTH: f64 = 72.0;
const SPARK_HEIGHT: f64 = 22.0;
const SPARK_MARGIN: f64 = 2.0;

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
        let points = |values: &[Option<f64>]| -> Vec<String> {
            values
                .iter()
                .enumerate()
                .filter_map(|(at, value)| {
                    let x = (at as f64 + 0.5) * slot;
                    value.map(|value| format!("{x:.1},{:.1}", scale.y(value)))
                })
                .collect()
        };
        let range = self.range.as_ref().map(|[low, high]| {
            let mut outline = points(high);
            outline.extend(points(low).into_iter().rev());
            outline.join(" ")
        });
        let every = self.names.len().div_ceil(MOST_NAMES).max(1);
        Chart {
            label: self
                .series
                .first()
                .map(|series| series.label.clone())
                .unwrap_or_default(),
            color: self.color,
            range,
            areas: Vec::new(),
            lines: Vec::new(),
            bars: Vec::new(),
            highest: (self.written)(scale.highest),
            slots: (0..self.names.len())
                .map(|at| Slot {
                    x: at as f64 * slot,
                    width: slot,
                    title: self.title(at),
                    bar: self.bar(at, slot, &scale),
                    href: None,
                    is_picked: false,
                })
                .collect(),
            marks: Vec::new(),
            names: self
                .names
                .iter()
                .enumerate()
                .step_by(every)
                .map(|(at, name)| Name {
                    at: middle(at, self.names.len()),
                    text: name.clone(),
                })
                .collect(),
            curves: self
                .series
                .iter()
                .enumerate()
                .map(|(at, series)| Curve {
                    label: series.label.clone(),
                    kind: series.kind,
                    points: if at == 0 && self.has_bars {
                        String::new()
                    } else {
                        points(&series.values).join(" ")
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
            Some(format!("{} : {}", series.label, (self.written)(value)))
        });
        std::iter::once(self.names[at].clone())
            .chain(values)
            .collect::<Vec<_>>()
            .join("\n")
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

/// `layers` piled up over `names`: a value says what each layer holds.
pub fn stacked(names: Vec<String>, layers: Vec<Layer>, written: &dyn Fn(f64) -> String) -> Chart {
    let count = names.len();
    let mut tops: Vec<Vec<f64>> = Vec::with_capacity(layers.len());
    for layer in &layers {
        let below = tops.last().cloned().unwrap_or_else(|| vec![0.0; count]);
        tops.push(
            (0..count)
                .map(|at| below[at] + layer.values.get(at).copied().unwrap_or_default())
                .collect(),
        );
    }
    let scale = Scale::around(tops.last().into_iter().flatten().copied());
    let slot = WIDTH / count.max(1) as f64;
    let line = |values: &[f64]| -> Vec<String> {
        values
            .iter()
            .enumerate()
            .map(|(at, value)| format!("{:.1},{:.1}", (at as f64 + 0.5) * slot, scale.y(*value)))
            .collect()
    };
    let zero = vec![0.0; count];
    let areas = layers
        .iter()
        .enumerate()
        .map(|(at, layer)| {
            let below = if at == 0 { &zero } else { &tops[at - 1] };
            let mut outline = line(&tops[at]);
            outline.extend(line(below).into_iter().rev());
            Area {
                label: layer.label.clone(),
                color: layer.color,
                points: outline.join(" "),
            }
        })
        .collect();
    let every = count.div_ceil(MOST_NAMES).max(1);
    Chart {
        label: layers
            .first()
            .map(|layer| layer.label.clone())
            .unwrap_or_default(),
        color: layers
            .first()
            .map_or("var(--series-1)", |layer| layer.color),
        curves: Vec::new(),
        range: None,
        areas,
        lines: Vec::new(),
        bars: Vec::new(),
        highest: written(scale.highest),
        slots: (0..count)
            .map(|at| Slot {
                x: at as f64 * slot,
                width: slot,
                title: std::iter::once(names[at].clone())
                    .chain(layers.iter().map(|layer| {
                        let value = layer.values.get(at).copied().unwrap_or_default();
                        format!("{} : {}", layer.label, written(value))
                    }))
                    .collect::<Vec<_>>()
                    .join("\n"),
                bar: None,
                href: None,
                is_picked: false,
            })
            .collect(),
        marks: Vec::new(),
        names: names
            .iter()
            .enumerate()
            .step_by(every)
            .map(|(at, name)| Name {
                at: middle(at, count),
                text: name.clone(),
            })
            .collect(),
    }
}

/// `layers` side by side over `names`, each a curve of its colour.
pub fn lines(names: Vec<String>, layers: Vec<Layer>, written: &dyn Fn(f64) -> String) -> Chart {
    let count = names.len();
    let scale = Scale::around(layers.iter().flat_map(|layer| layer.values.iter().copied()));
    let slot = WIDTH / count.max(1) as f64;
    let every = count.div_ceil(MOST_NAMES).max(1);
    Chart {
        label: layers
            .first()
            .map(|layer| layer.label.clone())
            .unwrap_or_default(),
        color: layers
            .first()
            .map_or("var(--series-1)", |layer| layer.color),
        curves: Vec::new(),
        range: None,
        areas: Vec::new(),
        lines: layers
            .iter()
            .map(|layer| Area {
                label: layer.label.clone(),
                color: layer.color,
                points: layer
                    .values
                    .iter()
                    .take(count)
                    .enumerate()
                    .map(|(at, value)| {
                        format!("{:.1},{:.1}", (at as f64 + 0.5) * slot, scale.y(*value))
                    })
                    .collect::<Vec<_>>()
                    .join(" "),
            })
            .collect(),
        bars: Vec::new(),
        highest: written(scale.highest),
        slots: (0..count)
            .map(|at| Slot {
                x: at as f64 * slot,
                width: slot,
                title: std::iter::once(names[at].clone())
                    .chain(layers.iter().filter_map(|layer| {
                        let value = layer.values.get(at)?;
                        Some(format!("{} : {}", layer.label, written(*value)))
                    }))
                    .collect::<Vec<_>>()
                    .join("\n"),
                bar: None,
                href: None,
                is_picked: false,
            })
            .collect(),
        marks: Vec::new(),
        names: names
            .iter()
            .enumerate()
            .step_by(every)
            .map(|(at, name)| Name {
                at: middle(at, count),
                text: name.clone(),
            })
            .collect(),
    }
}

/// The same as bars: those of a value stand beside each other in its slot.
pub fn grouped(names: Vec<String>, layers: Vec<Layer>, written: &dyn Fn(f64) -> String) -> Chart {
    let scale = Scale::around(layers.iter().flat_map(|layer| layer.values.iter().copied()));
    let slot = WIDTH / names.len().max(1) as f64;
    let width = slot * BAR_SHARE / layers.len().max(1) as f64;
    let start = slot * (1.0 - BAR_SHARE) / 2.0;
    let mut bars = Vec::new();
    for (rank, layer) in layers.iter().enumerate() {
        for (at, value) in layer.values.iter().take(names.len()).enumerate() {
            let (y, zero) = (scale.y(*value), scale.y(0.0));
            bars.push(ColoredBar {
                color: layer.color,
                bar: Bar {
                    x: at as f64 * slot + start + rank as f64 * width,
                    y: y.min(zero),
                    width,
                    height: (zero - y).abs(),
                },
            });
        }
    }
    let mut chart = lines(names, layers, written);
    // Only their names stay, for the legend.
    for line in &mut chart.lines {
        line.points.clear();
    }
    Chart { bars, ..chart }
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

/// The points of a small curve; `None` with fewer than two values.
pub fn spark(values: &[f64]) -> Option<String> {
    spark_within(values, SPARK_WIDTH, SPARK_HEIGHT)
}

/// The same in a frame of another size.
pub fn spark_within(values: &[f64], width: f64, height: f64) -> Option<String> {
    if values.len() < 2 {
        return None;
    }
    let highest = values.iter().copied().fold(f64::MIN_POSITIVE, f64::max);
    let step = (width - 2.0 * SPARK_MARGIN) / (values.len() - 1) as f64;
    let points = values.iter().enumerate().map(|(at, value)| {
        let risen = value.max(0.0) / highest * (height - 2.0 * SPARK_MARGIN);
        let x = SPARK_MARGIN + at as f64 * step;
        format!("{x:.1},{:.1}", height - SPARK_MARGIN - risen)
    });
    Some(points.collect::<Vec<_>>().join(" "))
}

/// Each value averaged with those before it, over `window` values.
pub fn moving_average(values: &[f64], window: usize) -> Vec<Option<f64>> {
    (0..values.len())
        .map(|at| {
            let around = &values[(at + 1).saturating_sub(window)..=at];
            Some(around.iter().sum::<f64>() / around.len() as f64)
        })
        .collect()
}
