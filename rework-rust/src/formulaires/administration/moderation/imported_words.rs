//! `POST /api/admin/banned-words`: the words of a list, added at once
//! (`administration::moderation::banned_words::save`).
use form_shared::page_form::{Sent, page_form};

page_form!(
    /// `banned_words.js` writes them in one field, those of the preview: each has its word,
    /// its category and whether it is on.
    ImportedWords,
    "imported_words",
    &[("words", Sent::Json)],
);
