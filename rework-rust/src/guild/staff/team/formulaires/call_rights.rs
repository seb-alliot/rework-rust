//! `POST /dashboard/{guild_id}/planning/calls/rights`: who may plan a call
//! (`guild::staff::call_rights::save_call_rights`). A list left out is emptied.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use entities_team::call_permission_config;
use form_shared::{
    leave_labels_to_page,
    settings_parts::{field_text, ids_sent, several_ids},
};

const ROLES: &str = "allowedRoleIds";
const MEMBERS: &str = "allowedUserIds";

#[form(schema = call_permission_config, fields = [mode])]
pub struct CallRights;

impl CallRights {
    pub const NAME: &'static str = "call_rights";

    /// What the route reads.
    pub fn body(&self) -> Value {
        json!({
            "mode": field_text(&self.form, "mode"),
            ROLES: ids_sent(&self.form, ROLES),
            MEMBERS: ids_sent(&self.form, MEMBERS),
        })
    }
}

#[async_trait]
impl RuniqueForm for CallRights {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        several_ids(form, ROLES);
        several_ids(form, MEMBERS);
        if let Some(mode) = form.field_mut("mode") {
            mode.set_required(true, Some(t("api.call_rights_mode_invalid").as_ref()));
        }
    }
}
