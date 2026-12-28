//! Who moderates the server: `POST /dashboard/{guild_id}/onboarding/staff`, and
//! `…/roles` for those the bot makes.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use entities_servers::guild;
use form_shared::{
    leave_labels_to_page, sent_in_camel_case,
    settings_parts::{field_text, id_sent, ids_sent, several_ids},
};

const STRUCTURE: &str = "structure";
const POLES: &str = "poles";

#[form(schema = guild, fields = [moderator_role_id, sanction_alert_channel_id])]
pub struct ServerStaff;

impl ServerStaff {
    pub const NAME: &'static str = "server_staff";

    /// What `guild::settings::save_settings` reads. The role is the one the usual rights
    /// of the staff go with too.
    pub fn changes(&self) -> Value {
        let role = id_sent(&self.form, "moderator_role_id");
        json!({
            "moderatorRoleId": role,
            "baseStaffRoleId": role,
            "sanctionAlertChannelId": id_sent(&self.form, "sanction_alert_channel_id"),
        })
    }
}

impl RuniqueForm for ServerStaff {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }
}

/// The hierarchy to make: its structure, and who leads what.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct StaffLadder {
    pub form: Forms,
}

impl StaffLadder {
    pub const NAME: &'static str = "staff_ladder";

    pub fn structure(&self) -> &str {
        field_text(&self.form, STRUCTURE)
    }

    pub fn poles(&self) -> Vec<String> {
        ids_sent(&self.form, POLES)
    }
}

impl FormAccess for StaffLadder {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        form.field(&TextField::plaintext(STRUCTURE));
        several_ids(form, POLES);
    }
}

impl RuniqueForm for StaffLadder {}
