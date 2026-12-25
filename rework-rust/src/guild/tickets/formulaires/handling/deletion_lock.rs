//! `POST /dashboard/{guild_id}/tickets/inbox/{ticket_id}/lock`: nobody deletes the ticket
//! for a while. `guild::tickets::deletion_lock` says who locks it and until when.
use runique::prelude::*;

use entities_support::ticket;
use form_shared::{
    leave_labels_to_page, name_field_as,
    sent_columns::{as_typed, words_or_none},
};

const REASON: &str = "deletion_lock_reason";
/// How long it lasts: no column, the end of it is.
const DURATION: &str = "durationMs";

#[form(schema = ticket, fields = [deletion_lock_reason])]
pub struct DeletionLock;

impl DeletionLock {
    pub const NAME: &'static str = "ticket_lock";

    /// How long it lasts, in milliseconds: for good without any.
    pub fn lasts(&self) -> Option<f64> {
        self.cleaned(DURATION)
    }

    pub fn reason(&self) -> Option<String> {
        words_or_none(self.forms(), REASON)
    }
}

impl RuniqueForm for DeletionLock {
    fn customize(form: &mut Forms) {
        as_typed(form, &[REASON]);
        form.field(&NumericField::float(DURATION));
        leave_labels_to_page(form);
        name_field_as(form, REASON, "reason");
    }
}
