//! A question a ticket asks before it opens.
use runique::prelude::*;

use super::ticket_kinds::new_id;
use pages_core::dashboard::shared::writing::translated_texts::text_with;

#[derive(Serialize)]
pub struct Question {
    /// Its number among those of its kind.
    pub(super) at: usize,
    pub(super) id: String,
    pub(super) label: String,
    pub(super) placeholder: String,
    pub(super) style: String,
    pub(super) required: bool,
    pub(super) choices: String,
}

impl Question {
    /// One more, the `place`th of its kind.
    pub fn new(at: usize, place: usize) -> Self {
        Self {
            at,
            id: format!("field_{}", new_id::<4>()),
            label: text_with(
                "e1_tickets_default_question_label",
                &[("index", &place.to_string())],
            ),
            placeholder: String::new(),
            style: "SHORT".to_string(),
            required: true,
            choices: String::new(),
        }
    }
}
