//! The sliders of the simple settings: each notch sets several fields at once.
use runique::prelude::serde_json::Value;
use runique::prelude::*;

use crate::pages::dashboard::shared::translated_texts::text;

/// As `components/forms/step_slider.html` takes it.
#[derive(Serialize)]
pub struct Slider {
    /// The fields each notch sets.
    pub steps: Value,
    pub names: Vec<String>,
}

/// The five texts `{name}_1` to `{name}_5`.
pub fn names(name: &str) -> Vec<String> {
    (1..=5)
        .map(|step| text(&format!("{name}_{step}")))
        .collect()
}
