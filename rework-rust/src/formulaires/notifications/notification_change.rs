//! `PATCH /api/dashboard/notifications/{id}`: reads or archives a notification,
//! or takes it back (`notifications::update`). The page sends it as `read`; the
//! handler reads `archived`, and gives `archived_at` with `add_value`.
use runique::prelude::*;

use crate::{
    entities::notification,
    formulaires::shared::{leave_labels_to_page, sent_as},
};

#[form(schema = notification, fields = [is_read])]
pub struct NotificationChange;

impl NotificationChange {
    pub const NAME: &'static str = "notification";
}

impl RuniqueForm for NotificationChange {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_as(form, "is_read", "read");
    }
}
