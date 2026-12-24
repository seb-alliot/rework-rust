//! `POST /dashboard/{guild_id}/setup/apply`: the channels, the roles and the modules to
//! lay out, as `server_setup.js` holds them. The bot judges them.
use runique::prelude::{
    serde_json::{Map, Value, from_str, json},
    *,
};

use form_shared::settings_parts::field_text;

const SELECTION: &str = "selection";
/// What is there already: an element of the plan to its Discord id.
const EXISTING: &str = "adopt";

/// Both are written as JSON.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct ServerLayout {
    pub form: Forms,
}

impl ServerLayout {
    pub const NAME: &'static str = "server_layout";

    /// Always a selection, empty when it can't be read: without one, the bot lays out
    /// the usual one.
    pub fn sent(&self) -> Value {
        let selection: Vec<String> =
            from_str(field_text(&self.form, SELECTION)).unwrap_or_default();
        let existing: Map<String, Value> =
            from_str(field_text(&self.form, EXISTING)).unwrap_or_default();
        json!({ SELECTION: selection, EXISTING: existing })
    }
}

impl FormAccess for ServerLayout {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        for name in [SELECTION, EXISTING] {
            form.field(&TextField::plaintext(name));
        }
    }
}

impl RuniqueForm for ServerLayout {}
