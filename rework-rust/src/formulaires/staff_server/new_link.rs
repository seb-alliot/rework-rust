//! `POST /dashboard/{guild_id}/staff-server`: ties the server of the staff. The bot
//! writes it, then gives the roles on Discord.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t};

use crate::{
    entities::staff_server_link,
    formulaires::shared::{
        leave_labels_to_page, sent_in_camel_case,
        settings_parts::{id_sent, written},
    },
};

#[form(
    schema = staff_server_link,
    fields = [staff_guild_id, sync_mode, simple_staff_role_id, main_log_channel_id]
)]
pub struct NewLink;

impl NewLink {
    pub const NAME: &'static str = "new_link";

    /// What the bot's route reads.
    pub fn body(&self) -> Value {
        json!({
            "staffGuildId": written(&self.form, "staff_guild_id"),
            "syncMode": written(&self.form, "sync_mode"),
            "simpleStaffRoleId": id_sent(&self.form, "simple_staff_role_id"),
            "mainLogChannelId": id_sent(&self.form, "main_log_channel_id"),
        })
    }
}

impl RuniqueForm for NewLink {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        if let Some(server) = form.field_mut("staff_guild_id") {
            let missing = t("dashboard.staff_server_err_id_required");
            server.set_required(true, Some(&missing));
        }
    }
}
