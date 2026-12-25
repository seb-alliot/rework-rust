//! The small curve beside a figure, and the average that smooths a curve.

/// The size of a small curve, as `components/analytics/sparkline.html` draws it.
const SPARK_WIDTH: f64 = 72.0;

const SPARK_HEIGHT: f64 = 22.0;

const SPARK_MARGIN: f64 = 2.0;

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
