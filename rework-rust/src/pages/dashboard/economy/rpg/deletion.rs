//! The button that deletes an adventure or a fish, or gives back the usual one.
use runique::prelude::Serialize;

use pages_core::dashboard::shared::writing::translated_texts::text;

#[derive(Serialize)]
pub struct Deletion {
    address: String,
    label: String,
    icon: &'static str,
    question: String,
    confirm_label: String,
    tone: &'static str,
}

impl Deletion {
    /// Gives back the usual one, which the server had changed. `words` starts
    /// the names of its texts.
    pub fn restoring(address: String, words: &str) -> Self {
        let label = text(&format!("{words}_restore_btn"));
        Self {
            address,
            label: label.clone(),
            icon: "rotate-ccw",
            question: format!(
                "{}\n\n{}",
                text(&format!("{words}_restore_confirm")),
                text(&format!("{words}_restore_confirm_desc"))
            ),
            confirm_label: label,
            tone: "warning",
        }
    }

    pub fn of(address: String, words: &str, question: String) -> Self {
        Self {
            address,
            label: text(&format!("{words}_delete_btn")),
            icon: "trash-2",
            question,
            confirm_label: text("common_delete"),
            tone: "danger",
        }
    }
}
