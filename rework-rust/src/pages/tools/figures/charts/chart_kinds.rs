//! The charts in layers, in lines and in groups of bars.
use super::{
    Area, BAR_SHARE, Bar, Chart, ColoredBar, Layer, Scale, WIDTH, joined, names_under, slots_of,
    title_of,
};

type Written<'a> = &'a dyn Fn(f64) -> String;

/// `layers` piled up over `names`: a value says what each layer holds.
pub fn stacked(names: Vec<String>, layers: Vec<Layer>, written: Written<'_>) -> Chart {
    let count = names.len();
    let mut tops: Vec<Vec<f64>> = Vec::with_capacity(layers.len());
    for layer in &layers {
        let below = tops.last();
        let top = (0..count)
            .map(|at| {
                below.map_or(0.0, |below| below[at])
                    + layer.values.get(at).copied().unwrap_or_default()
            })
            .collect();
        tops.push(top);
    }
    let scale = Scale::around(tops.last().into_iter().flatten().copied());
    let mut chart = framed(&names, &layers, written(scale.highest), |at, layer| {
        let value = layer.values.get(at).copied().unwrap_or_default();
        Some(written(value))
    });

    let point = |(at, value): (usize, &f64)| (middle_of(at, count), scale.y(*value));
    let zero = vec![0.0; count];
    let areas = layers.into_iter().enumerate().map(|(at, layer)| {
        let below = if at == 0 { &zero } else { &tops[at - 1] };
        let above = tops[at].iter().enumerate().map(point);
        Area {
            label: layer.label,
            color: layer.color,
            points: joined(above.chain(below.iter().enumerate().rev().map(point))),
        }
    });
    chart.areas = areas.collect();
    chart
}

/// `layers` side by side over `names`, each a curve of its colour.
pub fn lines(names: Vec<String>, layers: Vec<Layer>, written: Written<'_>) -> Chart {
    let count = names.len();
    let scale = scale_of(&layers);
    let mut chart = side_by_side(&names, &layers, &scale, written);
    let lines = layers.into_iter().map(|layer| {
        let values = layer.values.iter().take(count).enumerate();
        Area {
            label: layer.label,
            color: layer.color,
            points: joined(values.map(|(at, value)| (middle_of(at, count), scale.y(*value)))),
        }
    });
    chart.lines = lines.collect();
    chart
}

/// The same as bars: those of a value stand beside each other in its slot.
pub fn grouped(names: Vec<String>, layers: Vec<Layer>, written: Written<'_>) -> Chart {
    let scale = scale_of(&layers);
    let slot = WIDTH / names.len().max(1) as f64;
    let width = slot * BAR_SHARE / layers.len().max(1) as f64;
    let start = slot * (1.0 - BAR_SHARE) / 2.0;
    let mut chart = side_by_side(&names, &layers, &scale, written);
    for (rank, layer) in layers.iter().enumerate() {
        for (at, value) in layer.values.iter().take(names.len()).enumerate() {
            let (y, zero) = (scale.y(*value), scale.y(0.0));
            chart.bars.push(ColoredBar {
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
    // Only their names, for the legend.
    let legend = layers.into_iter().map(|layer| Area {
        label: layer.label,
        color: layer.color,
        points: String::new(),
    });
    chart.lines = legend.collect();
    chart
}

/// The middle of the slot `at`, in the chart's own units.
fn middle_of(at: usize, count: usize) -> f64 {
    (at as f64 + 0.5) * (WIDTH / count.max(1) as f64)
}

fn scale_of(layers: &[Layer]) -> Scale {
    Scale::around(layers.iter().flat_map(|layer| layer.values.iter().copied()))
}

/// The frame of layers that don't pile up: a layer without a value says nothing of it.
fn side_by_side(names: &[String], layers: &[Layer], scale: &Scale, written: Written<'_>) -> Chart {
    framed(names, layers, written(scale.highest), |at, layer| {
        layer.values.get(at).map(|value| written(*value))
    })
}

/// A chart with nothing drawn yet. `said`: what the slot of a value says of a layer.
fn framed(
    names: &[String],
    layers: &[Layer],
    highest: String,
    said: impl Fn(usize, &Layer) -> Option<String>,
) -> Chart {
    let first = layers.first();
    let title = |at: usize| {
        let lines = layers
            .iter()
            .filter_map(|layer| Some((layer.label.as_str(), said(at, layer)?)));
        title_of(&names[at], lines)
    };
    Chart {
        label: first.map(|layer| layer.label.clone()).unwrap_or_default(),
        color: first.map_or("var(--series-1)", |layer| layer.color),
        curves: Vec::new(),
        range: None,
        areas: Vec::new(),
        lines: Vec::new(),
        bars: Vec::new(),
        highest,
        slots: slots_of(names.len(), title),
        marks: Vec::new(),
        names: names_under(names),
    }
}
