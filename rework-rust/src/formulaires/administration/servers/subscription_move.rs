//! `POST /api/admin/guilds/{guild_id}/billing/transfer`: moves a subscription
//! to another server. The bot's route (`admin.ts`).
use runique::{prelude::*, translation::t};

use crate::administration::show_as_id;
use form_shared::refuse;

const TARGET: &str = "targetGuildId";
const INVALID: &str = "dashboard.abil_transfer_invalid_guild";

/// By hand: the server is a key, looked for and not written.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct SubscriptionMove {
    pub form: Forms,
}

impl SubscriptionMove {
    pub const NAME: &'static str = "subscription_move";
}

impl FormAccess for SubscriptionMove {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        let why = t(INVALID);
        let mut target = TextField::text(TARGET).placeholder(&t("dashboard.cns_bil_move_ph"));
        target.set_required(true, Some(&why));
        form.field(&target);
        show_as_id(form, TARGET);
        form.field_attr(TARGET, "pattern", r"\d{15,25}")
            .field_attr(TARGET, "title", &why);
    }
}

#[async_trait]
impl RuniqueForm for SubscriptionMove {
    async fn clean_field(&mut self, name: &str) -> bool {
        let sent = self.form.fields()[name].value();
        let is_id =
            (15..=25).contains(&sent.len()) && sent.bytes().all(|byte| byte.is_ascii_digit());
        name != TARGET || is_id || refuse(self.forms_mut(), name, INVALID)
    }
}
