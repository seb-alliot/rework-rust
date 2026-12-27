//! The figures that open nothing.
use runique::prelude::*;

use tools::{
    figures::{charts::spark, measures::Change},
    writing::translated_texts::{number, text},
};

/// A figure that opens nothing, of `components/admin/still_figures.html`.
#[derive(Serialize)]
pub struct StillFigure {
    label: String,
    value: String,
    /// Said under it, small.
    hint: Option<String>,
    /// The points of its small curve.
    spark: Option<String>,
    /// Against the period before.
    change: Option<Change>,
}

impl StillFigure {
    pub fn of(label: &str, value: String) -> Self {
        Self {
            label: text(label),
            value,
            hint: None,
            spark: None,
            change: None,
        }
    }

    pub fn count(label: &str, count: usize) -> Self {
        Self::of(label, number(count as i64))
    }

    pub fn hint(self, hint: Option<String>) -> Self {
        Self { hint, ..self }
    }

    pub fn changed(self, change: Option<Change>) -> Self {
        Self { change, ..self }
    }

    pub fn recent(self, values: &[f64]) -> Self {
        Self {
            spark: spark(values),
            ..self
        }
    }
}
