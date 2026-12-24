//! What the settings of a module say of their numbers.
use runique::prelude::Serialize;

use crate::dashboard::shared::writing::translated_texts::text_with;

/// A whole number, and what to say of it: `components/forms/ranged_number.html`.
#[derive(Serialize)]
pub struct Limits {
    min: i64,
    max: i64,
    hint: String,
    refused: String,
}

impl Limits {
    /// `refused`: the name of a text with `{min}` and `{max}`.
    pub fn of((min, max): (i64, i64), hint: String, refused: &str) -> Self {
        Self {
            min,
            max,
            hint,
            refused: ranged(refused, (min, max)),
        }
    }
}

/// The text `name`, its `{min}` and its `{max}` filled.
pub fn ranged(name: &str, (min, max): (i64, i64)) -> String {
    text_with(
        name,
        &[("min", &min.to_string()), ("max", &max.to_string())],
    )
}

/// What `components/forms/folded_guards.html` says once closed; `{count}` is
/// filled as its fields are edited.
#[derive(Serialize)]
pub struct Folded {
    pub some: String,
    pub none: String,
    pub wrong: String,
}
