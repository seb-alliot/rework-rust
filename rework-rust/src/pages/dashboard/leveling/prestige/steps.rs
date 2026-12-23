//! The sliders of the simple settings: each notch sets several fields at once.
use runique::prelude::serde_json::Value;
use runique::prelude::*;

use crate::pages::dashboard::shared::translated_texts::text;

/// As `components/forms/step_slider.html` takes it.
#[derive(Serialize)]
pub struct Slider {
    /// The fields each notch sets, as the form shows them.
    pub steps: Value,
    pub names: Vec<String>,
}

impl Slider {
    pub fn new(steps: Value, names: [&str; 5]) -> Self {
        Self {
            steps,
            names: names.into_iter().map(text).collect(),
        }
    }
}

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
