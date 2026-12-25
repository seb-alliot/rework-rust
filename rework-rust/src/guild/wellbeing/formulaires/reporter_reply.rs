//! `POST /dashboard/{guild_id}/wellbeing/cases/{case_id}/reply`: an answer to who reported
//! a case. `guild::wellbeing::case_follow_up` seals it, saves it, and holds its own route
//! to the same rules.
use runique::{prelude::*, translation::t};

use base::common::web::sent_values::cut_text;
use entities_support::wellbeing_reporter_message;
use form_shared::{
    leave_labels_to_page, name_field_as, sent_columns::as_typed, settings_parts::field_text,
};

const LONGEST: usize = 500;
const CONTENT: &str = "content";

#[form(schema = wellbeing_reporter_message, fields = [content])]
pub struct ReporterReply;

impl ReporterReply {
    pub const NAME: &'static str = "reply";
    pub const NEEDS_CONTENT: &'static str = "api.wellbeing_message_required";

    /// What is kept of the message `sent`.
    pub fn content_in(sent: &str) -> &str {
        cut_text(sent, LONGEST)
    }

    pub fn content(&self) -> &str {
        Self::content_in(field_text(self.forms(), CONTENT))
    }
}

impl RuniqueForm for ReporterReply {
    fn customize(form: &mut Forms) {
        as_typed(form, &[CONTENT]);
        if let Some(content) = form.field_mut(CONTENT) {
            content.set_required(true, Some(t(Self::NEEDS_CONTENT).as_ref()));
        }
        leave_labels_to_page(form);
        name_field_as(form, CONTENT, "message");
    }
}
