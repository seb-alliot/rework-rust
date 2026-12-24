//! What the sliders of the simple settings work out from the saved figures.

/// A share as the forms show it: 0.05 is 5.
pub fn percent(share: f64) -> i64 {
    (share * 100.0).round() as i64
}

/// The step of a field that holds `value`: `usual`, unless it is finer already.
pub fn step_of(value: f64, usual: &'static str) -> &'static str {
    let steps = value / usual.parse::<f64>().unwrap_or(1.0);
    if (steps - steps.round()).abs() < 1e-9 {
        usual
    } else {
        "any"
    }
}
