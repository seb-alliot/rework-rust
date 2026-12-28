//! `POST /dashboard/{guild_id}/onboarding/activation`: the code (`KB-…`) that opens
//! Kotbo to the server.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use form_shared::settings_parts::field_text;

const CODE: &str = "code";

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct SetupCode {
    pub form: Forms,
}

impl SetupCode {
    pub const NAME: &'static str = "setup_code";

    /// What the bot reads: it knows the codes, and says why one is refused.
    pub fn body(&self) -> Value {
        json!({ CODE: field_text(&self.form, CODE) })
    }
}

impl FormAccess for SetupCode {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        form.field(&TextField::plaintext(CODE));
    }
}

impl RuniqueForm for SetupCode {}
