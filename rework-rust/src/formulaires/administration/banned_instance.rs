//! `POST /api/admin/instances/{client_id}/ban`: bans a self-hosted bot
//! (`administration::self_hosted::ban`), by its account and by its machine.
use runique::{prelude::*, translation::t};

use crate::{
    entities::banned_instance,
    formulaires::shared::{leave_labels_to_page, refuse},
};

const MODES: [&str; 2] = ["SHUTDOWN", "DISABLE_FEATURES"];
const MODE_MISSING: &str = "api.instance_ban_mode_missing";

#[form(schema = banned_instance, fields = [mode, reason])]
pub struct BannedInstance;

impl BannedInstance {
    pub const NAME: &'static str = "instance_ban";
}

#[async_trait]
impl RuniqueForm for BannedInstance {
    fn customize(form: &mut Forms) {
        if let Some(mode) = form.field_mut("mode") {
            mode.set_required(true, Some(&t(MODE_MISSING)));
        }
        leave_labels_to_page(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        name != "mode"
            || MODES.contains(&self.form.fields()[name].value())
            || refuse(self.forms_mut(), name, MODE_MISSING)
    }
}
