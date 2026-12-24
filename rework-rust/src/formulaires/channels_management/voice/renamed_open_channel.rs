//! `PATCH …/channels-management/temp-voice/channels/{id}`: another name for a
//! voice channel a member opened. The bot's route (`channels-management.ts`).
use runique::{prelude::*, translation::t};

use crate::channels_management::LONGEST_NAME;

/// Sent blank, the route leaves the name as it is; past `LONGEST_NAME`, Discord
/// refuses it.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct RenamedOpenChannel {
    pub form: Forms,
}

impl RenamedOpenChannel {
    pub const NAME: &'static str = "renamed_open_channel";
}

impl FormAccess for RenamedOpenChannel {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        form.field(&TextField::text("name"));
        form.field_attr("name", "maxlength", &LONGEST_NAME.to_string())
            .field_attr("name", "aria-label", &t("dashboard.cm_col_channel_name"));
    }
}

impl RuniqueForm for RenamedOpenChannel {}
