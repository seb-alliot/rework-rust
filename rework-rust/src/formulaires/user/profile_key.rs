//! `POST /dashboard/{guild_id}/profile/api_keys/create`: a key of the public API, made by a
//! member of the staff for their own tools (`guild::staff::api_keys::add`).
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use crate::formulaires::shared::settings_parts::{ids_sent, several_ids, written};

const KEY_NAME: &str = "name";
const PERMISSIONS: &str = "permissions";

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct ProfileKey {
    pub form: Forms,
}

impl ProfileKey {
    pub const NAME: &'static str = "profile_key";

    pub fn sent(&self) -> Value {
        json!({
            KEY_NAME: written(&self.form, KEY_NAME),
            PERMISSIONS: ids_sent(&self.form, PERMISSIONS),
        })
    }
}

impl FormAccess for ProfileKey {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        form.field(&TextField::plaintext(KEY_NAME));
        several_ids(form, PERMISSIONS);
    }
}

#[async_trait]
impl RuniqueForm for ProfileKey {
    async fn clean(&mut self) -> Result<(), StrMap> {
        if !ids_sent(&self.form, PERMISSIONS).is_empty() {
            return Ok(());
        }
        let why = t("dashboard.pf_select_permission").into_owned();
        Err(StrMap::from([(PERMISSIONS.to_string(), why)]))
    }
}
