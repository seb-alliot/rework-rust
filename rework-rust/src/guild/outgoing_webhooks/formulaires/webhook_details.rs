//! `POST /dashboard/{guild_id}/webhooks` and `…/webhooks/{webhook_id}`: a webhook, new
//! or not. `guild::outgoing_webhooks` checks the address further and writes it.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use form_shared::settings_parts::{field_text, ids_sent, several_ids};

const EVENTS: &str = "events";

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct WebhookDetails {
    pub form: Forms,
}

impl WebhookDetails {
    pub const NAME: &'static str = "webhook";

    /// What the route reads. `*`, among the events, is every one of them.
    pub fn body(&self) -> Value {
        json!({
            "name": field_text(&self.form, "name"),
            "url": field_text(&self.form, "url"),
            "events": ids_sent(&self.form, EVENTS),
        })
    }
}

impl FormAccess for WebhookDetails {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        form.field(&TextField::text("name"));
        form.field(&TextField::text("url"));
        several_ids(form, EVENTS);
    }
}

#[async_trait]
impl RuniqueForm for WebhookDetails {
    async fn clean(&mut self) -> Result<(), StrMap> {
        let (field, why) = if field_text(&self.form, "name").is_empty() {
            ("name", "owh_form_name_required")
        } else if !field_text(&self.form, "url").starts_with("https://") {
            ("url", "owh_form_https_required")
        } else if ids_sent(&self.form, EVENTS).is_empty() {
            (EVENTS, "owh_form_events_required")
        } else {
            return Ok(());
        };
        let why = t(&format!("dashboard.{why}")).into_owned();
        Err(StrMap::from([(field.to_string(), why)]))
    }
}
