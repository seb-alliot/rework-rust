//! `POST /api/dashboard/updates/{update_id}/vote`: a vote on an announcement of
//! Kotbo (`updates::vote`, which gives the key of the vote, knows how many
//! answers there are and which server the member is really on).
use runique::{prelude::*, translation::t};

use crate::{
    entities::broadcast_poll_vote,
    formulaires::shared::{leave_labels_to_page, sent_in_camel_case},
};

#[form(schema = broadcast_poll_vote, fields = [option_index, guild_id])]
pub struct PollAnswer;

impl PollAnswer {
    /// Not `update`: `{update_id}` would be taken for the vote to change.
    pub const NAME: &'static str = "vote";

    pub fn option(&self) -> Option<i32> {
        self.cleaned("option_index")
    }
}

impl RuniqueForm for PollAnswer {
    fn customize(form: &mut Forms) {
        let why = t("api.poll_option_invalid");
        let mut option = NumericField::integer("option_index").min_i64(0, &why);
        option.set_required(true, Some(why.as_ref()));
        form.field(&option);
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        form.field_required("guild_id", false);
    }
}
