//! `PUT /api/dashboard/guilds/{guild_id}/wellbeing/profiles/{subject_user_id}/tags`:
//! the tags of a person (`guild::wellbeing::profile_changes::write_tags`, which
//! only keeps those of the cell).
use runique::prelude::*;

use crate::{
    entities::wellbeing_profile,
    formulaires::shared::{leave_labels_to_page, sent_as},
};

#[form(schema = wellbeing_profile, fields = [tag_ids])]
pub struct ProfileTags;

impl ProfileTags {
    pub const NAME: &'static str = "profile";
}

impl RuniqueForm for ProfileTags {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_as(form, "tag_ids", "tagIds");
    }
}
