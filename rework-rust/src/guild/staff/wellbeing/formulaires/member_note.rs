//! `POST /dashboard/{guild_id}/members/{user_id}/case/wellbeing/notes`: a note on a member
//! the cell follows, from their case. Sealing it needs the file it goes in: the route
//! checks and writes it.
use runique::prelude::serde_json::{Value, json};

use form_shared::{
    page_form::{Sent::Words, page_form},
    settings_parts::field_text,
};

page_form!(
    /// `revealed` is there when the page shows the other notes.
    MemberNote,
    "followed_member_note",
    &[
        ("content", Words),
        ("subjectName", Words),
        ("sensitive", Words),
        ("revealed", Words),
    ],
);

impl MemberNote {
    pub fn note(&self) -> Value {
        json!({
            "content": field_text(&self.form, "content"),
            "subjectName": field_text(&self.form, "subjectName"),
            "sensitive": self.has("sensitive"),
        })
    }

    pub fn shows_others(&self) -> bool {
        self.has("revealed")
    }

    fn has(&self, name: &str) -> bool {
        !field_text(&self.form, name).is_empty()
    }
}
