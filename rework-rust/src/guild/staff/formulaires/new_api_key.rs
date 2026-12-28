//! `POST /dashboard/{guild_id}/profile/api_keys/create`: a key of the public API, made by
//! a member of the staff for their own tools. `guild::staff::api_keys` makes the key, and
//! holds its own route to the same rules.
use runique::{
    prelude::*,
    translation::{t, tf},
};

use entities_team::api_key;
use form_shared::{
    leave_labels_to_page, once_each, refuse,
    sent_columns::{as_list, as_typed, listed},
    settings_parts::{field_text, several_ids},
};

/// What a key may be allowed to do.
const KNOWN_PERMISSIONS: [&str; 2] = ["recruitment:forms", "recruitment:manage"];

const NAMED: &str = "name";
const PERMISSIONS: &str = "permissions";

#[form(schema = api_key, fields = [name, permissions])]
pub struct NewApiKey;

/// The name of a key made without one.
pub fn usual_name() -> String {
    t("defaults.api_key_name").into_owned()
}

impl NewApiKey {
    pub const NAME: &'static str = "new_api_key";

    /// The permissions `sent`, each once, or why one of them is refused.
    pub fn permissions_in(sent: Vec<String>) -> Result<Vec<String>, String> {
        let is_known = |sent: &String| KNOWN_PERMISSIONS.contains(&sent.as_str());
        if sent.iter().all(is_known) {
            Ok(once_each(sent))
        } else {
            let known = KNOWN_PERMISSIONS.join(", ");
            Err(tf("api.api_key_permission_unknown", &[&known]))
        }
    }

    /// What the key is called: `usual_name` without a name.
    pub fn key_name(&self) -> String {
        match field_text(self.forms(), NAMED) {
            "" => usual_name(),
            name => name.to_string(),
        }
    }

    pub fn permissions(&self) -> Vec<String> {
        listed(self.forms(), PERMISSIONS)
    }
}

#[async_trait]
impl RuniqueForm for NewApiKey {
    fn customize(form: &mut Forms) {
        as_typed(form, &[NAMED]);
        several_ids(form, PERMISSIONS);
        leave_labels_to_page(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        if name == PERMISSIONS {
            as_list(self.forms_mut(), name);
            if self.permissions().is_empty() {
                return refuse(self.forms_mut(), name, "dashboard.pf_select_permission");
            }
        }
        true
    }
}
