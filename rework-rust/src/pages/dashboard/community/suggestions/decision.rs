//! What the staff makes of a suggestion.
use runique::prelude::*;

use crate::answer::Status;
use pages_core::dashboard::shared::writing::translated_texts::{text, text_with};

/// The longest answer to a suggestion.
const LONGEST_RESPONSE: u32 = 1000;

#[derive(Serialize)]
pub(super) struct Decision {
    needs_comment: bool,
    longest: u32,
    too_long: String,
    /// As `components/actions/segmented.html` takes them.
    choices: Vec<StatusChoice>,
}

#[derive(Serialize)]
struct StatusChoice {
    value: &'static str,
    label: String,
}

impl Decision {
    pub(super) fn of(needs_comment: bool) -> Self {
        let choice = |status: Status, label: &str| StatusChoice {
            value: status.code(),
            label: text(label),
        };
        Self {
            needs_comment,
            longest: LONGEST_RESPONSE,
            too_long: text_with(
                "suggestions_decision_comment_too_long",
                &[("max", &LONGEST_RESPONSE.to_string())],
            ),
            choices: Status::ALL
                .into_iter()
                .filter(|status| *status != Status::Pending)
                .map(|status| choice(status, status.label()))
                // Only for one already decided: `decision.js` hides it.
                .chain([choice(Status::Pending, "suggestions_decision_reopen")])
                .collect(),
        }
    }
}
