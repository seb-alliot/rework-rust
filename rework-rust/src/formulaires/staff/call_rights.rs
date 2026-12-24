//! `POST /api/dashboard/guilds/{guild_id}/calls/config`: who may plan a call
//! (`guild::staff::call_rights::write`). The lists go as JSON; one left out is
//! emptied.
use runique::{prelude::*, translation::t};

use crate::{
    entities::call_permission_config,
    formulaires::shared::{leave_labels_to_page, sent_in_camel_case},
};

#[form(schema = call_permission_config, fields = [mode, allowed_role_ids, allowed_user_ids])]
pub struct CallRights;

impl CallRights {
    pub const NAME: &'static str = "call_rights";
}

#[async_trait]
impl RuniqueForm for CallRights {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        if let Some(mode) = form.field_mut("mode") {
            mode.set_required(true, Some(t("api.call_rights_mode_invalid").as_ref()));
        }
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        if name.starts_with("allowed_") && self.cleaned::<Vec<String>>(name).is_none() {
            self.add_value(name, "[]");
        }
        true
    }
}
