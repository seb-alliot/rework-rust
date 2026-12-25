//! `POST /dashboard/{guild_id}/wellbeing/profiles/{user_id}/notes`: a note on a person.
//! `guild::wellbeing::profile_changes` opens their file under the name sent, seals the
//! note, saves it, and holds its own route to the same rules.
use runique::{prelude::*, translation::t};

use base::common::web::sent_values::cut_text;
use entities_support::wellbeing_profile_note;
use form_shared::{
    leave_labels_to_page,
    sent_columns::as_typed,
    settings_parts::{field_text, toggle},
};

const LONGEST: usize = 4000;
const LONGEST_NAME: usize = 100;

const CONTENT: &str = "content";
/// Health or private life: it is kept less long, and hidden until a click.
const SENSITIVE: &str = "sensitive";
/// The name of the person: a column of their file, not of the note.
const SUBJECT: &str = "subjectName";

#[form(schema = wellbeing_profile_note, fields = [content, sensitive])]
pub struct ProfileNote;

impl ProfileNote {
    pub const NAME: &'static str = "new_note";
    pub const NEEDS_CONTENT: &'static str = "api.wellbeing_note_required";

    /// What is kept of the note `sent`.
    pub fn content_in(sent: &str) -> &str {
        cut_text(sent, LONGEST)
    }

    /// What is kept of the name `sent`.
    pub fn subject_in(sent: &str) -> &str {
        cut_text(sent, LONGEST_NAME)
    }

    pub fn content(&self) -> &str {
        Self::content_in(field_text(self.forms(), CONTENT))
    }

    /// Empty when the page doesn't know it.
    pub fn subject(&self) -> &str {
        Self::subject_in(field_text(self.forms(), SUBJECT))
    }

    pub fn is_sensitive(&self) -> bool {
        self.cleaned(SENSITIVE).unwrap_or_default()
    }
}

impl RuniqueForm for ProfileNote {
    fn customize(form: &mut Forms) {
        as_typed(form, &[CONTENT, SUBJECT]);
        toggle(form, SENSITIVE);
        if let Some(content) = form.field_mut(CONTENT) {
            content.set_required(true, Some(t(Self::NEEDS_CONTENT).as_ref()));
        }
        leave_labels_to_page(form);
    }
}
