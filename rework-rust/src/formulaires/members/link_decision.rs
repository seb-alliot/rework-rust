//! `PATCH /api/dashboard/guilds/{guild_id}/linked-accounts/{id}`: confirms or
//! rejects a link between accounts (`guild::members::double_accounts::decide`).
use runique::{prelude::*, translation::t};

use crate::{entities::linked_account, formulaires::shared::leave_labels_to_page};

#[form(schema = linked_account, fields = [status])]
pub struct LinkDecision;

impl LinkDecision {
    pub const NAME: &'static str = "link";
}

impl RuniqueForm for LinkDecision {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        if let Some(status) = form.field_mut("status") {
            status.set_required(true, Some(&t("api.link_status_missing")));
        }
    }
}
