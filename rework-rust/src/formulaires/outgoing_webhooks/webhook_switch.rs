//! `POST /dashboard/{guild_id}/webhooks/{webhook_id}/switch`: turns a webhook on or
//! off (`guild::outgoing_webhooks::change`).
use runique::prelude::*;

use crate::formulaires::shared::settings_parts::{ON, toggle, written};

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct WebhookSwitch {
    pub form: Forms,
}

impl WebhookSwitch {
    pub const NAME: &'static str = "webhook_switch";

    pub fn is_on(&self) -> bool {
        written(&self.form, "enabled") == ON
    }
}

impl FormAccess for WebhookSwitch {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        toggle(form, "enabled");
    }
}

#[async_trait]
impl RuniqueForm for WebhookSwitch {}
