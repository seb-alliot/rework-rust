//! The sliders of the simple settings: each notch sets two fields at once.
use runique::prelude::serde_json::{Value as Json, json};
use runique::prelude::*;

use super::rules::{ACTIVITY_STEPS, JACKPOT_STEPS};
use pages_core::dashboard::shared::writing::translated_texts::text;

/// As `components/forms/step_slider.html` takes it.
#[derive(Serialize)]
pub struct Slider {
    /// The fields each notch sets, by their name in the form.
    steps: Json,
    names: Vec<String>,
}

/// How often a jackpot falls, and how much more it gives.
pub fn jackpot() -> Slider {
    let steps = JACKPOT_STEPS.iter().map(|&(chance, multiplier)| {
        json!({"dropJackpotChance": chance, "dropJackpotMultiplier": multiplier})
    });
    Slider {
        steps: steps.collect(),
        names: [
            "drop_jackpot_step_1",
            "drop_jackpot_step_2",
            "drop_jackpot_step_3",
        ]
        .map(text)
        .into(),
    }
}

/// How lively the channel of a kind must be: `messages` and `window` are the
/// names of its two fields.
pub fn activity(messages: &str, window: &str) -> Slider {
    let steps = ACTIVITY_STEPS
        .iter()
        .map(|&(count, minutes)| json!({messages: count, window: minutes}));
    Slider {
        steps: steps.collect(),
        names: [
            "drop_activity_step_1",
            "drop_activity_step_2",
            "drop_activity_step_3",
            "drop_activity_step_4",
            "drop_activity_step_5",
        ]
        .map(text)
        .into(),
    }
}
