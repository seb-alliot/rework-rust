//! `POST /api/dashboard/guilds/{guild_id}/staff/polls/vote`: a vote of the
//! staff (`guild::staff::polls::cast_vote`, which checks the poll and replaces
//! the member's former vote).
use runique::{prelude::*, translation::t};

use crate::{
    entities::staff_poll_vote,
    formulaires::shared::{leave_labels_to_page, sent_in_camel_case},
};

#[form(schema = staff_poll_vote, fields = [poll_id, option_id])]
pub struct PollVote;

impl PollVote {
    pub const NAME: &'static str = "poll_vote";
}

impl RuniqueForm for PollVote {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        for name in ["poll_id", "option_id"] {
            if let Some(field) = form.field_mut(name) {
                field.set_required(true, Some(t("api.poll_vote_incomplete").as_ref()));
            }
        }
    }
}
