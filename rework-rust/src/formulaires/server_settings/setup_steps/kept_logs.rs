//! `POST /dashboard/{guild_id}/onboarding/logs`: how long the messages are kept, and
//! where the logs are published.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use form_shared::settings_parts::{field_text, id_sent};

const RETENTION: &str = "retention";
const CHANNEL: &str = "logChannelId";

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct KeptLogs {
    pub form: Forms,
}

impl KeptLogs {
    pub const NAME: &'static str = "kept_logs";

    /// The name of the duration picked, among those of the step.
    pub fn retention(&self) -> &str {
        field_text(&self.form, RETENTION)
    }

    /// What `guild::settings::save_settings` reads.
    pub fn channel(&self) -> Value {
        json!({ CHANNEL: id_sent(&self.form, CHANNEL) })
    }
}

impl FormAccess for KeptLogs {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        for name in [RETENTION, CHANNEL] {
            form.field(&TextField::plaintext(name));
        }
    }
}

impl RuniqueForm for KeptLogs {}
