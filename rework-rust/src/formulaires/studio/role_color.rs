//! `POST /dashboard/{guild_id}/role-colors/apply`: the color of a role. The bot checks
//! both, and says why it refuses.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use form_shared::settings_parts::field_text;

const ROLE: &str = "roleId";
const COLOR: &str = "color";

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct RoleColor {
    pub form: Forms,
}

impl RoleColor {
    pub const NAME: &'static str = "role_color";

    /// What the bot reads.
    pub fn body(&self) -> Value {
        json!({
            "roleId": field_text(&self.form, ROLE),
            "color": field_text(&self.form, COLOR),
        })
    }
}

impl FormAccess for RoleColor {
    impl_form_access!();

    // Drawn by the page.
    fn register_fields(form: &mut Forms) {
        for name in [ROLE, COLOR] {
            form.field(&TextField::plaintext(name));
        }
    }
}

impl RuniqueForm for RoleColor {}
