//! `POST /api/admin/admins`: gives an account the administration of Kotbo
//! (`administration::moderation::accounts`).
use runique::prelude::*;

use crate::administration::{ACCOUNT, add_account};
use base::common::writing::format::is_discord_id;
use form_shared::refuse;

/// By hand: the account is the key of the table.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct GlobalAdmin {
    pub form: Forms,
}

impl GlobalAdmin {
    pub const NAME: &'static str = "global_admin";
}

impl FormAccess for GlobalAdmin {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        add_account(
            form,
            "dashboard.cns_sec_admin_id",
            "dashboard.cns_sec_admin_id_ph",
        );
    }
}

#[async_trait]
impl RuniqueForm for GlobalAdmin {
    async fn clean_field(&mut self, name: &str) -> bool {
        name != ACCOUNT
            || is_discord_id(self.form.fields()[name].value())
            || refuse(self.forms_mut(), name, "api.discord_account_not_found")
    }
}
