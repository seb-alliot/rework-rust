//! `POST /api/dashboard/guilds/{guild_id}/wellbeing/cases/{case_id}/reporter-reply`:
//! an answer to who reported a case
//! (`guild::wellbeing::case_follow_up::reply`, which cuts and seals the message,
//! and gives `case_id`, `from_reporter` and `author_id`).
use runique::{prelude::*, translation::t};

use super::sealing::clean_sealed;
use crate::{
    entities::wellbeing_reporter_message,
    formulaires::shared::{leave_labels_to_page, sent_as},
};

#[form(schema = wellbeing_reporter_message, fields = [content])]
pub struct ReporterReply;

impl ReporterReply {
    pub const NAME: &'static str = "reply";
}

#[async_trait]
impl RuniqueForm for ReporterReply {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_as(form, "content", "message");
        if let Some(content) = form.field_mut("content") {
            let why = t("api.wellbeing_message_required");
            content.set_required(true, Some(why.as_ref()));
        }
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        name != "content" || clean_sealed(self, name)
    }
}
