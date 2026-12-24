//! What runs now, beside the settings of a module.
use runique::prelude::Serialize;

use crate::dashboard::shared::writing::translated_texts::text;

/// As `components/birthdays/status_panel.html` takes it.
#[derive(Serialize)]
pub struct StatusRow {
    pub label: String,
    pub value: String,
    pub muted: bool,
    pub divider: bool,
}

impl StatusRow {
    pub fn of(label: &str, value: String) -> Self {
        Self {
            label: text(label),
            value,
            muted: false,
            divider: false,
        }
    }
}
