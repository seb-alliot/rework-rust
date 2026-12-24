//! `POST /api/dashboard/guilds/{guild_id}/staff-server/{link_id}/mappings`:
//! which role of the staff's server stands for which of the community's
//! (`guild::staff_server::role_mappings::add`, which gives `link_id` and looks
//! for the roles on Discord).
use runique::prelude::*;

use crate::{
    entities::staff_server_role_mapping,
    formulaires::shared::{leave_labels_to_page, sent_in_camel_case},
};

#[form(
    schema = staff_server_role_mapping,
    fields = [
        staff_role_id, main_discord_role_id, staff_discord_role_id
    ]
)]
pub struct RoleMapping;

impl RoleMapping {
    pub const NAME: &'static str = "mapping";
}

impl RuniqueForm for RoleMapping {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }
}
