//! `PATCH /api/dashboard/guilds/{guild_id}/tickets/{ticket_id}/properties`: how
//! urgent a ticket is (`guild::tickets::priority_and_tags`).
use runique::{prelude::*, translation::t};

use crate::{entities::ticket, formulaires::shared::leave_labels_to_page};

/// Each priority, and its text.
const PRIORITIES: [(&str, &str); 4] = [
    ("LOW", "dashboard.th_priority_low"),
    ("NORMAL", "dashboard.th_priority_normal"),
    ("HIGH", "dashboard.th_priority_high"),
    ("URGENT", "dashboard.th_priority_urgent"),
];

#[form(schema = ticket, fields = [priority])]
pub struct Priority;

impl Priority {
    /// `save` changes the ticket of the address, `{ticket_id}`.
    pub const NAME: &'static str = "ticket";
}

impl RuniqueForm for Priority {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        let priorities = PRIORITIES
            .iter()
            .map(|(value, label)| ((*value).to_string(), t(label).into_owned()))
            .collect();
        form.field_choices("priority", "", priorities);
        if let Some(priority) = form.field_mut("priority") {
            priority.set_required(true, Some(t("api.ticket_priority_unknown").as_ref()));
        }
        form.field_attr("priority", "class", "tp-select");
    }
}
