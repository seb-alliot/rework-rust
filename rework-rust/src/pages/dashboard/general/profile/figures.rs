//! The band of figures above a tab.
use runique::prelude::*;

#[derive(Serialize)]
pub struct Figure {
    pub label: String,
    pub value: String,
    pub note: String,
}

impl Figure {
    pub fn new(label: String, value: String, note: String) -> Self {
        Self { label, value, note }
    }
}
