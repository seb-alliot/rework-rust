//! `POST /dashboard/{guild_id}/profile/notes/{member_id}/add`: what a manager writes about a
//! member of the staff. The bot keeps it.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use crate::formulaires::shared::settings_parts::written;

const CATEGORY: &str = "category";
const TITLE: &str = "title";
const CONTENT: &str = "content";

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct ManagerNote {
    pub form: Forms,
}

impl ManagerNote {
    pub const NAME: &'static str = "manager_note";

    pub fn sent(&self) -> Value {
        json!({
            "category": written(&self.form, CATEGORY),
            "title": written(&self.form, TITLE),
            "content": written(&self.form, CONTENT),
        })
    }
}

impl FormAccess for ManagerNote {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        for name in [CATEGORY, TITLE, CONTENT] {
            form.field(&TextField::plaintext(name));
        }
    }
}

impl RuniqueForm for ManagerNote {}
