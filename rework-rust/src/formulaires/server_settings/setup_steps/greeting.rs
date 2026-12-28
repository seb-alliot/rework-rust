//! `POST /dashboard/{guild_id}/onboarding/greeting`: what a newcomer reads first.
use runique::prelude::*;

use form_shared::settings_parts::field_text;

const MESSAGE: &str = "message";

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct SetupGreeting {
    pub form: Forms,
}

impl SetupGreeting {
    pub const NAME: &'static str = "setup_greeting";

    /// `None` for the one the setup offers.
    pub fn message(&self) -> Option<&str> {
        Some(field_text(&self.form, MESSAGE)).filter(|message| !message.is_empty())
    }
}

impl FormAccess for SetupGreeting {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        form.field(&TextField::plaintext(MESSAGE));
    }
}

impl RuniqueForm for SetupGreeting {}
