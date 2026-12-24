//! What the component `onboarding_screen` writes around a step.
use runique::prelude::*;

use super::step_list::{STEPS, Step};
use pages_core::dashboard::shared::writing::translated_texts::text;

#[derive(Serialize)]
pub struct Frame {
    /// The steps the screen is shown for, separated by a space.
    steps: String,
    label: String,
    icon: &'static str,
    layout: &'static str,
    back: String,
    preview_hint: String,
}

impl Frame {
    pub fn of(step: &str) -> Self {
        Self::shared_by(&[step])
    }

    /// The same screen for several steps: it carries the name of the first.
    pub fn shared_by(steps: &[&str]) -> Self {
        let first: &Step = STEPS
            .iter()
            .find(|step| steps.first() == Some(&step.key))
            .unwrap_or(&STEPS[0]);
        Self {
            steps: steps.join(" "),
            label: text(first.label),
            icon: first.icon,
            layout: first.layout,
            back: text("ppf_back_short"),
            preview_hint: text("onb_shell_preview_hint"),
        }
    }
}
