//! The numbers the forms of the game ask for.
use runique::prelude::*;

use pages_core::dashboard::shared::writing::translated_texts::text;

/// The bot's own limit for what the players earn.
pub const REWARD: (i64, i64) = (0, 1_000_000);

/// As `rpg_figures` of `components/rpg/fields.html` takes it.
#[derive(Serialize)]
pub struct Figure {
    pub name: &'static str,
    pub label: String,
    pub value: i64,
    pub min: i64,
    pub max: i64,
    /// Empty without one.
    pub hint: String,
}

impl Figure {
    /// `label`: its text.
    pub fn of(name: &'static str, label: &str, value: i64, range: (i64, i64)) -> Self {
        Self::labelled(name, text(label), value, range)
    }

    /// The same with a label already written.
    pub fn labelled(name: &'static str, label: String, value: i64, range: (i64, i64)) -> Self {
        let (min, max) = range;
        Self {
            name,
            label,
            value,
            min,
            max,
            hint: String::new(),
        }
    }

    /// `hint`: its text.
    pub fn hinted(self, hint: &str) -> Self {
        Self {
            hint: text(hint),
            ..self
        }
    }
}
