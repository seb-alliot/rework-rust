//! One choice among several that need explaining, or one in a short list.
use runique::prelude::*;

use crate::pages::dashboard::shared::translated_texts::text;

/// As `components/forms/choice_cards.html` takes it.
#[derive(Serialize)]
pub struct Card {
    pub value: &'static str,
    pub label: String,
    pub hints: Vec<String>,
}

/// `value`, the name of its text, then those of what it means.
pub type Described = (&'static str, &'static str, &'static [&'static str]);

pub fn cards(choices: &[Described]) -> Vec<Card> {
    choices
        .iter()
        .map(|(value, label, hints)| Card {
            value,
            label: text(label),
            hints: hints.iter().map(|hint| text(hint)).collect(),
        })
        .collect()
}
