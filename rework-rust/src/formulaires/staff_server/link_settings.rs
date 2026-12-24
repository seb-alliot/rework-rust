//! `POST /dashboard/{guild_id}/staff-server/{link_id}/{setting}`: one setting of the
//! link between a community's server and its staff's, written as soon as it changes
//! (`guild::staff_server::links::change`).
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use crate::{
    entities::staff_server_link,
    formulaires::shared::{
        leave_labels_to_page, sent_in_camel_case,
        settings_parts::{id_sent, toggle},
    },
};

#[form(
    schema = staff_server_link,
    fields = [
        modlog_mirror_channel_id, sanction_report_channel_id, internal_report_channel_id,
        recruitment_alert_channel_id, recruitment_on_staff_server, separate_staff_pages,
        staff_recruitment_category_id, onboarding_invite_enabled, onboarding_invite_channel_id,
        offboarding_alert_channel_id, enabled
    ]
)]
pub struct LinkSettings;

/// The channels and the category, `null` for none: as sent, then their column.
const PLACES: [(&str, &str); 7] = [
    ("modlogMirrorChannelId", "modlog_mirror_channel_id"),
    ("sanctionReportChannelId", "sanction_report_channel_id"),
    ("internalReportChannelId", "internal_report_channel_id"),
    ("recruitmentAlertChannelId", "recruitment_alert_channel_id"),
    (
        "staffRecruitmentCategoryId",
        "staff_recruitment_category_id",
    ),
    ("onboardingInviteChannelId", "onboarding_invite_channel_id"),
    ("offboardingAlertChannelId", "offboarding_alert_channel_id"),
];
const SWITCHES: [(&str, &str); 4] = [
    ("enabled", "enabled"),
    ("onboardingInviteEnabled", "onboarding_invite_enabled"),
    ("recruitmentOnStaffServer", "recruitment_on_staff_server"),
    ("separateStaffPages", "separate_staff_pages"),
];

impl LinkSettings {
    pub const NAME: &'static str = "link";

    /// `setting` alone, as the route reads it; `None` for one the page doesn't change.
    pub fn changed(&self, setting: &str) -> Option<Value> {
        let column = |known: &[(&str, &'static str)]| {
            let found = known.iter().find(|(sent, _)| *sent == setting);
            found.map(|(_, column)| *column)
        };
        let value = if let Some(place) = column(&PLACES) {
            id_sent(&self.form, place)
        } else {
            let switch = column(&SWITCHES)?;
            json!(self.cleaned::<bool>(switch).unwrap_or_default())
        };
        Some(json!({ setting: value }))
    }
}

impl RuniqueForm for LinkSettings {
    fn customize(form: &mut Forms) {
        for (_, column) in SWITCHES {
            toggle(form, column);
        }
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }
}
