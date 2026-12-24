//! `POST /api/dashboard/guilds/{guild_id}/wellbeing/profiles/{subject_user_id}/notes/{note_id}/extend`:
//! why a note is kept longer
//! (`guild::wellbeing::profile_changes::extend_note`, which cuts and seals the
//! reason, and gives the new end of the note and who extends it).
use runique::{prelude::*, translation::t};

use super::sealing::clean_sealed;
use crate::{
    entities::wellbeing_profile_note,
    formulaires::shared::{leave_labels_to_page, sent_as},
};

const REASON: &str = "extended_reason";

#[form(schema = wellbeing_profile_note, fields = [extended_reason])]
pub struct NoteExtension;

impl NoteExtension {
    pub const NAME: &'static str = "note";
}

#[async_trait]
impl RuniqueForm for NoteExtension {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_as(form, REASON, "reason");
        if let Some(reason) = form.field_mut(REASON) {
            let why = t("api.wellbeing_note_reason_required");
            reason.set_required(true, Some(why.as_ref()));
        }
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        name != REASON || clean_sealed(self, name)
    }
}
