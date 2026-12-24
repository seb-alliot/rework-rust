//! `POST /api/dashboard/guilds/{guild_id}/channel-health/alerts/{alert_id}/resolve`:
//! what was done about an alert (`guild::channels::channel_health::resolve`).
//! The page sends `action` and, when there is one, `note`.
use runique::{prelude::*, translation::t};

use crate::{
    entities::channel_health_alert,
    formulaires::shared::{leave_labels_to_page, refuse, sent_as},
};

const DECISIONS: [&str; 2] = ["APPLIED", "DISMISSED"];
const INVALID: &str = "api.channel_health_action_invalid";

#[form(schema = channel_health_alert, fields = [status, resolved_note])]
pub struct ResolvedAlert;

impl ResolvedAlert {
    pub const NAME: &'static str = "resolved_alert";
}

#[async_trait]
impl RuniqueForm for ResolvedAlert {
    fn customize(form: &mut Forms) {
        if let Some(status) = form.field_mut("status") {
            status.set_required(true, Some(&t(INVALID)));
        }
        leave_labels_to_page(form);
        sent_as(form, "status", "action");
        sent_as(form, "resolved_note", "note");
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        name != "status"
            || DECISIONS.contains(&self.form.fields()[name].value())
            || refuse(self.forms_mut(), name, INVALID)
    }
}
