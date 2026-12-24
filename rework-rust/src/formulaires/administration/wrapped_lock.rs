//! `PUT /api/admin/wrapped/lock/{guild_id}`: opens or closes a server's Wrapped
//! (`administration::wrapped::lock`). The page sends it as `open`, where `null`
//! takes the setting away.
use runique::prelude::*;

use crate::{
    entities::wrapped_guild_setting,
    formulaires::shared::{leave_labels_to_page, refuse, sent_as},
};

const OPEN: &str = "lock_override";

#[form(schema = wrapped_guild_setting, fields = [lock_override])]
pub struct WrappedLock;

impl WrappedLock {
    pub const NAME: &'static str = "wrapped_lock";
}

#[async_trait]
impl RuniqueForm for WrappedLock {
    fn customize(form: &mut Forms) {
        // Unlike a box, it tells a setting taken away from a closed one.
        form.field(&HiddenField::new(OPEN));
        leave_labels_to_page(form);
        sent_as(form, OPEN, "open");
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        name != OPEN
            || ["", "true", "false"].contains(&self.form.fields()[name].value())
            || refuse(self.forms_mut(), name, "api.value_invalid")
    }
}
