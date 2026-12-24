//! `POST /api/dashboard/guilds/{guild_id}/tickets/{ticket_id}/lock`: a ticket
//! nobody may delete for a while (`guild::tickets::deletion_lock::lock`, which
//! gives who locks it and, from `durationMs`, until when).
use runique::prelude::*;

use crate::{
    entities::ticket,
    formulaires::shared::{leave_labels_to_page, sent_as},
};

#[form(schema = ticket, fields = [deletion_lock_reason])]
pub struct DeletionLock;

impl DeletionLock {
    /// The ticket of the address: the route has checked it is one of the server.
    pub const NAME: &'static str = "ticket";
}

impl RuniqueForm for DeletionLock {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_as(form, "deletion_lock_reason", "reason");
    }
}
