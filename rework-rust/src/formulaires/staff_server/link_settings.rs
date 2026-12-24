//! `PATCH /api/dashboard/guilds/{guild_id}/staff-server/{link_id}`: the link
//! between a community's server and its staff's
//! (`guild::staff_server::links::change`).
use runique::prelude::*;

use crate::{
    entities::staff_server_link,
    formulaires::shared::{leave_labels_to_page, sent_in_camel_case},
};

#[form(
    schema = staff_server_link,
    fields = [
        sync_mode, simple_staff_role_id, main_log_channel_id, staff_log_channel_id,
        modlog_mirror_channel_id, sanction_report_channel_id, internal_report_channel_id,
        recruitment_alert_channel_id, recruitment_on_staff_server, separate_staff_pages,
        staff_recruitment_category_id, onboarding_invite_enabled, onboarding_invite_channel_id,
        offboarding_alert_channel_id, enabled
    ]
)]
pub struct LinkSettings;

impl LinkSettings {
    pub const NAME: &'static str = "link";
}

impl RuniqueForm for LinkSettings {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }
}
