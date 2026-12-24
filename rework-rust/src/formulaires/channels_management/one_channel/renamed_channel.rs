//! `PATCH /api/dashboard/guilds/{guild_id}/channels-management/channel/{id}`:
//! another name for a channel. The bot's route (`channels-management.ts`).
use runique::{prelude::*, translation::t};

use crate::channels_management::LONGEST_NAME;
use base::common::web::sent_values::cut_text;

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct RenamedChannel {
    pub form: Forms,
}

impl RenamedChannel {
    pub const NAME: &'static str = "renamed_channel";
}

impl FormAccess for RenamedChannel {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        let mut name = TextField::text("name");
        let why = t("dashboard.api_err_tv_channel_name_invalid");
        name.set_required(true, Some(&why));
        form.field(&name);
        // `channels_management/by_channel.js` puts the channel in `{name}`.
        form.field_attr("name", "maxlength", &LONGEST_NAME.to_string())
            .field_attr("name", "aria-label", &t("dashboard.cm_bc_rename_prompt"));
    }
}

#[async_trait]
impl RuniqueForm for RenamedChannel {
    async fn clean_field(&mut self, name: &str) -> bool {
        if name == "name" {
            let kept = cut_text(self.form.fields()[name].value(), LONGEST_NAME).to_string();
            self.add_value(name, &kept);
        }
        true
    }
}
