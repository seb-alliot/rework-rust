//! `PATCH /api/dashboard/guilds/{guild_id}/staff/config`: the roles, the
//! channels and the discipline of the staff (`guild::staff::settings::change`).
use runique::prelude::*;

use crate::{
    entities::guild,
    formulaires::shared::{leave_labels_to_page, sent_in_camel_case},
};

const USUAL_MODE: &str = "MANUAL";

#[form(
    schema = guild,
    fields = [
        base_staff_role_id, test_staff_role_id, former_staff_role_id, chief_staff_role_id,
        chief_staff_user_id, meeting_announcement_channel_id, meeting_voice_channel_id,
        staff_announcement_channel_id, warns_to_demote, warns_to_blacklist,
        blacklist_permanent_by_default, action_mode, demote_remove_all_roles
    ]
)]
pub struct StaffSettings;

impl StaffSettings {
    /// The server of the address: its own row, even inside a network.
    pub const NAME: &'static str = "guild";
}

#[async_trait]
impl RuniqueForm for StaffSettings {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        for name in ["warns_to_demote", "warns_to_blacklist", "action_mode"] {
            form.field_required(name, false);
        }
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        // Alone or in a mention; none for anything without a digit.
        if name.ends_with("_role_id") || name.ends_with("_user_id") || name.ends_with("_channel_id")
        {
            let sent = self.cleaned::<String>(name).unwrap_or_default();
            let id: String = sent.chars().filter(char::is_ascii_digit).collect();
            self.add_value(name, &id);
        } else if name.starts_with("warns_") && self.cleaned::<i32>(name).is_none() {
            self.add_value(name, "0");
        } else if name == "action_mode" && self.cleaned::<String>(name).is_none() {
            self.add_value(name, USUAL_MODE);
        }
        true
    }
}
