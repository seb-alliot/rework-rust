//! `POST /api/admin/blacklist`: shuts an account out of Kotbo. The bot's route
//! (`admin.ts`).
use runique::{prelude::*, translation::t};

use crate::administration::{ACCOUNT, add_account};
use base::common::writing::format::is_discord_id;
use entities::global_blacklist;
use form_shared::{leave_labels_to_page, refuse};

/// An account already shut out only gets another reason.
#[form(schema = global_blacklist, fields = [reason])]
pub struct GlobalBan;

impl GlobalBan {
    pub const NAME: &'static str = "ban";
}

#[async_trait]
impl RuniqueForm for GlobalBan {
    fn customize(form: &mut Forms) {
        form.field_placeholder("reason", &t("dashboard.cns_sec_reason_ph"))
            .field_attr("reason", "aria-label", &t("dashboard.cns_sec_reason"));
        let what = "dashboard.cns_sec_banned_id";
        add_account(form, what, what);
        leave_labels_to_page(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        name != ACCOUNT
            || is_discord_id(self.form.fields()[name].value())
            || refuse(self.forms_mut(), name, "api.discord_account_not_found")
    }
}
