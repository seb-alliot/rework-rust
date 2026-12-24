//! `POST /dashboard/{guild_id}/staff-server/{link_id}/mappings`:
//! which role of the staff's server stands for which of the community's
//! (`guild::staff_server::role_mappings::add`, which gives `link_id` and looks
//! for the roles on Discord).
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t};

use crate::{
    entities::staff_server_role_mapping,
    formulaires::shared::{
        leave_labels_to_page, sent_in_camel_case,
        settings_parts::{id_sent, written},
    },
};

const MAIN_ROLE: &str = "main_discord_role_id";
const STAFF_ROLE: &str = "staff_discord_role_id";

#[form(
    schema = staff_server_role_mapping,
    fields = [main_discord_role_id, staff_discord_role_id]
)]
pub struct RoleMapping;

impl RoleMapping {
    pub const NAME: &'static str = "mapping";

    /// What the route reads.
    pub fn body(&self) -> Value {
        json!({
            "mainDiscordRoleId": id_sent(&self.form, MAIN_ROLE),
            "staffDiscordRoleId": id_sent(&self.form, STAFF_ROLE),
        })
    }
}

#[async_trait]
impl RuniqueForm for RoleMapping {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }

    /// One of both roles at least.
    async fn clean(&mut self) -> Result<(), StrMap> {
        let is_empty = |column| written(&self.form, column).is_empty();
        if is_empty(MAIN_ROLE) && is_empty(STAFF_ROLE) {
            let why = t("dashboard.staff_server_err_role_required").into_owned();
            return Err(StrMap::from([(MAIN_ROLE.to_string(), why)]));
        }
        Ok(())
    }
}
