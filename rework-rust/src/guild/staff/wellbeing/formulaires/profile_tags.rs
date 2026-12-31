//! `POST /dashboard/{guild_id}/wellbeing/profiles/{user_id}/tags`: the tags of a person.
//! `guild::wellbeing::profile_changes` only keeps those of the cell, and saves them.
use runique::prelude::*;

use entities_support::wellbeing_profile;
use form_shared::{
    leave_labels_to_page, name_field_as,
    sent_columns::{as_list, as_typed, listed},
    settings_parts::field_text,
};

const TAGS: &str = "tag_ids";
/// The tag just taken off: the page still sends it among the others.
const REMOVED: &str = "removed";

#[form(schema = wellbeing_profile, fields = [tag_ids])]
pub struct ProfileTags;

impl ProfileTags {
    pub const NAME: &'static str = "profile";

    /// The tags as they are once the one picked is put on or taken off.
    pub fn tag_ids(&self) -> Vec<String> {
        let removed = field_text(self.forms(), REMOVED);
        let mut tags = listed(self.forms(), TAGS);
        tags.retain(|tag| tag != removed);
        tags
    }
}

#[async_trait]
impl RuniqueForm for ProfileTags {
    fn customize(form: &mut Forms) {
        as_typed(form, &[TAGS, REMOVED]);
        leave_labels_to_page(form);
        name_field_as(form, TAGS, "tagIds");
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        if name == TAGS {
            as_list(self.forms_mut(), name);
        }
        true
    }
}
