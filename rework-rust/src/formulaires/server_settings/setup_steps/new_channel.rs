//! `POST /dashboard/{guild_id}/onboarding/channel`: a channel the bot makes, for a
//! step that asks for one the server doesn't have.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use form_shared::settings_parts::field_text;

const PURPOSE: &str = "purpose";

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct NewChannel {
    pub form: Forms,
}

impl NewChannel {
    pub const NAME: &'static str = "setup_channel";

    /// What the bot reads: it knows the purposes, and refuses any other.
    pub fn body(&self) -> Value {
        json!({ PURPOSE: field_text(&self.form, PURPOSE) })
    }
}

impl FormAccess for NewChannel {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        form.field(&TextField::plaintext(PURPOSE));
    }
}

impl RuniqueForm for NewChannel {}
