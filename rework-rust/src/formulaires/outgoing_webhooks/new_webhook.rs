//! `POST /api/dashboard/guilds/{guild_id}/outgoing-webhooks`: where the
//! server's events are sent (`guild::outgoing_webhooks::create`).
use runique::{prelude::*, translation::t};

use crate::{
    common::sent_values::cut, entities::outgoing_webhook,
    formulaires::shared::leave_labels_to_page, guild::outgoing_webhooks::LONGEST_NAME,
};

#[form(schema = outgoing_webhook, fields = [name])]
pub struct NewWebhook;

impl NewWebhook {
    pub const NAME: &'static str = "webhook";
}

#[async_trait]
impl RuniqueForm for NewWebhook {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        if let Some(field) = form.field_mut("name") {
            field.set_required(true, Some(&t("api.webhook_name_missing")));
        }
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        if name == "name" {
            let sent = self.cleaned::<String>(name).unwrap_or_default();
            self.add_value(name, cut(&sent, LONGEST_NAME));
        }
        true
    }
}
