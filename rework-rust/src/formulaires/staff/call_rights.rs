//! `POST /dashboard/{guild_id}/planning/calls/rights`: who may plan a call
//! (`guild::staff::call_rights::write`). A list left out is emptied.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use crate::{
    entities::call_permission_config,
    formulaires::shared::{
        leave_labels_to_page,
        settings_parts::{ids_sent, several_ids, written},
    },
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
            "mode": written(&self.form, "mode"),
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
