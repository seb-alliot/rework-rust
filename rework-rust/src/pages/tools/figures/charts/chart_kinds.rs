//! The charts in layers, in lines and in groups of bars.
use super::{
    Area, BAR_SHARE, Bar, Chart, ColoredBar, Layer, MOST_NAMES, Name, Scale, Slot, WIDTH, middle,
};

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
