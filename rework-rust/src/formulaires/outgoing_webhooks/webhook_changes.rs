//! `PATCH /api/dashboard/guilds/{guild_id}/outgoing-webhooks/{webhook_id}`:
//! what changes on a webhook (`guild::outgoing_webhooks::change`).
use runique::prelude::*;

use crate::{
    common::sent_values::cut, entities::outgoing_webhook,
    formulaires::shared::leave_labels_to_page, guild::outgoing_webhooks::LONGEST_NAME,
};

#[form(schema = outgoing_webhook, fields = [name, enabled])]
pub struct WebhookChanges;

impl WebhookChanges {
    /// `{webhook_id}` of the address names the row to change.
    pub const NAME: &'static str = "webhook";
}

#[async_trait]
impl RuniqueForm for WebhookChanges {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        // Left empty, it stays as it is.
        form.field_required("name", false);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        if name == "name" {
            let sent = self.cleaned::<String>(name).unwrap_or_default();
            self.add_value(name, cut(&sent, LONGEST_NAME));
        }
        true
    }
}
