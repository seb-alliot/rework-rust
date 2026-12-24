//! The form that gives or takes points.
use runique::prelude::*;

use pages_core::dashboard::shared::writing::translated_texts::{text, text_with};

/// The most points the staff gives or takes at once, and the longest reason.
const MOST_POINTS: u32 = 1000;

const LONGEST_REASON: u32 = 200;

#[derive(Serialize)]
pub struct Adjustment {
    most: u32,
    refused: String,
    longest_reason: u32,
    /// As `components/actions/segmented.html` takes them.
    directions: [Direction; 2],
}

#[derive(Serialize)]
struct Direction {
    value: &'static str,
    label: String,
}

impl Default for Adjustment {
    fn default() -> Self {
        let direction = |value, label| Direction {
            value,
            label: text(label),
        };
        Self {
            most: MOST_POINTS,
            refused: text_with(
                "rep_adjust_amount_error",
                &[("max", &MOST_POINTS.to_string())],
            ),
            longest_reason: LONGEST_REASON,
            directions: [
                direction("add", "rep_adjust_add"),
                direction("remove", "rep_adjust_remove"),
            ],
        }
    }
}
