//! `POST /api/dashboard/guilds/{guild_id}/tutoring/periods/{period_id}/logs`:
//! what an apprentice did (`guild::tutoring::tutoring_changes::add_log`, which
//! gives `period_id`).
use runique::{prelude::*, translation::t};

use crate::{
    common::sent_values::cut, entities::tutoring_log, formulaires::shared::leave_labels_to_page,
};

const LONGEST_ENTRY: usize = 4000;

#[form(schema = tutoring_log, fields = [content])]
pub struct LogbookEntry;

impl LogbookEntry {
    pub const NAME: &'static str = "log";
}

#[async_trait]
impl RuniqueForm for LogbookEntry {
    fn customize(form: &mut Forms) {
        let mut content = TextField::textarea("content").rows(3);
        content.set_required(true, Some(t("api.tutoring_log_empty").as_ref()));
        form.field(&content);
        leave_labels_to_page(form);
        let ask = t("dashboard.tu_logbook_ph");
        form.field_placeholder("content", &ask)
            .field_attr("content", "maxlength", &LONGEST_ENTRY.to_string())
            .field_attr("content", "aria-label", &ask);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        if name == "content" {
            let content = self.cleaned::<String>(name).unwrap_or_default();
            self.add_value(name, cut(&content, LONGEST_ENTRY));
        }
        true
    }
}
