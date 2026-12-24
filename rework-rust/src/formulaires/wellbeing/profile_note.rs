//! `POST /api/dashboard/guilds/{guild_id}/wellbeing/profiles/{subject_user_id}/notes`:
//! a note on a person (`guild::wellbeing::profile_changes::add_note`, which
//! opens their file under `subjectName`, cuts and seals the note, and gives
//! `profile_id`, its author and `expires_at`).
use runique::{prelude::*, translation::t};

use super::sealing::clean_sealed;
use crate::{entities::wellbeing_profile_note, formulaires::shared::leave_labels_to_page};

#[form(schema = wellbeing_profile_note, fields = [content, sensitive])]
pub struct ProfileNote;

impl ProfileNote {
    pub const NAME: &'static str = "new_note";
}

#[async_trait]
impl RuniqueForm for ProfileNote {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        if let Some(content) = form.field_mut("content") {
            let why = t("api.wellbeing_note_required");
            content.set_required(true, Some(why.as_ref()));
        }
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        name != "content" || clean_sealed(self, name)
    }
}
