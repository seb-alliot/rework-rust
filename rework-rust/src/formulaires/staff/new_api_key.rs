//! `POST /api/dashboard/guilds/{guild_id}/api-keys`: a key of the public API
//! (`guild::staff::api_keys::add`, which makes the key and gives the columns
//! that describe it). `permissions` goes as a JSON list.
use runique::{
    prelude::{serde_json::json, *},
    translation::tf,
};

use crate::{
    entities::api_key,
    formulaires::shared::{leave_labels_to_page, refuse_saying},
};

const PERMISSIONS: [&str; 2] = ["recruitment:forms", "recruitment:manage"];
const USUAL_NAME: &str = "Mon clé API";

#[form(schema = api_key, fields = [name, permissions])]
pub struct NewApiKey;

impl NewApiKey {
    pub const NAME: &'static str = "new_api_key";
}

#[async_trait]
impl RuniqueForm for NewApiKey {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        form.field_required("name", false);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        match name {
            "name" if self.cleaned::<String>(name).is_none() => {
                self.add_value(name, USUAL_NAME);
            }
            "permissions" => {
                let mut permissions = self.cleaned::<Vec<String>>(name).unwrap_or_default();
                if permissions
                    .iter()
                    .any(|sent| !PERMISSIONS.contains(&sent.as_str()))
                {
                    let why = tf("api.api_key_permission_unknown", &[PERMISSIONS.join(", ")]);
                    return refuse_saying(&mut self.form, name, why);
                }
                let mut known = HashSet::new();
                permissions.retain(|permission| known.insert(permission.clone()));
                self.add_value(name, &json!(permissions).to_string());
            }
            _ => {}
        }
        true
    }
}
