//! The choices of a form, as its components take them.
use runique::prelude::{Serialize, serde_json::Value};

use crate::dashboard::shared::writing::translated_texts::text;

/// As `components/forms/choice_cards.html` takes it.
#[derive(Serialize)]
pub struct ChoiceCard {
    pub value: &'static str,
    pub label: String,
    pub hints: Vec<String>,
}

/// As `components/forms/picked_members.html` takes it.
#[derive(Serialize)]
pub struct PickedMember {
    pub id: String,
    pub name: String,
    pub avatar_url: Option<String>,
}

/// As `components/actions/segmented.html` takes it.
#[derive(Serialize)]
pub struct Segment {
    pub value: &'static str,
    pub label: String,
    pub icon: &'static str,
    pub title: &'static str,
}

impl Segment {
    /// A choice told by its text alone.
    pub fn of(value: &'static str, label: String) -> Self {
        Self {
            value,
            label,
            icon: "",
            title: "",
        }
    }
}

/// As `components/forms/step_slider.html` takes it.
#[derive(Serialize)]
pub struct Slider {
    /// The fields each notch sets, as the form shows them.
    pub steps: Value,
    pub names: Vec<String>,
}

impl Slider {
    /// `names`: the texts of the notches.
    pub fn new(steps: Value, names: [&str; 5]) -> Self {
        Self {
            steps,
            names: names.into_iter().map(text).collect(),
        }
    }
}
