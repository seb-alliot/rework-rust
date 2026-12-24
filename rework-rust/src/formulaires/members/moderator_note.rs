//! `PATCH /api/dashboard/guilds/{guild_id}/members/{user_id}/note`: what the
//! moderators know of a member (`guild::members::moderator_note`).
use runique::{prelude::*, translation::t};

use crate::{
    entities::member_profile,
    formulaires::shared::{leave_labels_to_page, sent_as},
};

const NOTE: &str = "moderator_note";

#[form(schema = member_profile, fields = [moderator_note])]
pub struct ModeratorNote;

impl ModeratorNote {
    /// The address names the member, not their profile: the handler finds it.
    pub const NAME: &'static str = "profile";

    /// `None` to erase it.
    pub fn note(&self) -> Option<String> {
        self.cleaned::<String>(NOTE).filter(|note| !note.is_empty())
    }
}

impl RuniqueForm for ModeratorNote {
    fn customize(form: &mut Forms) {
        form.field(&TextField::textarea(NOTE));
        leave_labels_to_page(form);
        sent_as(form, NOTE, "note");
        form.field_placeholder(NOTE, &t("dashboard.mcm_add_note_placeholder"))
            .field_attr(NOTE, "rows", "2")
            .field_attr(NOTE, "class", "case-note");
    }
}
