//! `POST /dashboard/{guild_id}/wellbeing/profiles/{user_id}/notes/{note_id}/extend`: why a
//! note is kept longer. `guild::wellbeing::profile_changes` seals the reason, saves it, and
//! holds its own route to the same rules.
use runique::{prelude::*, translation::t};

use base::common::web::sent_values::cut_text;
use entities_support::wellbeing_profile_note;
use form_shared::{
    leave_labels_to_page, name_field_as, sent_columns::as_typed, settings_parts::field_text,
};

const LONGEST: usize = 500;
const REASON: &str = "extended_reason";

#[form(schema = wellbeing_profile_note, fields = [extended_reason])]
pub struct NoteExtension;

impl NoteExtension {
    pub const NAME: &'static str = "note";
    pub const NEEDS_REASON: &'static str = "api.wellbeing_note_reason_required";

    /// What is kept of the reason `sent`.
    pub fn reason_in(sent: &str) -> &str {
        cut_text(sent, LONGEST)
    }

    pub fn reason(&self) -> &str {
        Self::reason_in(field_text(self.forms(), REASON))
    }
}

impl RuniqueForm for NoteExtension {
    fn customize(form: &mut Forms) {
        as_typed(form, &[REASON]);
        if let Some(reason) = form.field_mut(REASON) {
            reason.set_required(true, Some(t(Self::NEEDS_REASON).as_ref()));
        }
        leave_labels_to_page(form);
        name_field_as(form, REASON, "reason");
    }
}
