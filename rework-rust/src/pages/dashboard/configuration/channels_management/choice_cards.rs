//! One choice among several that need explaining, or one in a short list.

use pages_core::dashboard::shared::{
    forms::shown_choices::ChoiceCard, writing::translated_texts::text,
};

/// `value`, the name of its text, then those of what it means.
pub type Described = (&'static str, &'static str, &'static [&'static str]);

pub fn cards(choices: &[Described]) -> Vec<ChoiceCard> {
    choices
        .iter()
        .map(|(value, label, hints)| ChoiceCard {
            value,
            label: text(label),
            hints: hints.iter().map(|hint| text(hint)).collect(),
        })
        .collect()
}
