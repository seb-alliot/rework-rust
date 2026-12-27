//! `POST /dashboard/{guild_id}/recruitment/settings`: where the journal of the
//! recruitment and its interviews go, and what refuses an application by itself
//! (`guild::recruitment::settings::save_settings`).
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use entities_servers::guild;
use form_shared::{
    leave_labels_to_page, sent_in_camel_case,
    settings_parts::{ON, field_text, id_sent, numbers_sent, toggle},
};

#[form(schema = guild, fields = [recruitment_category_id, recruitment_log_channel_id])]
pub struct RecruitmentSettings;

const REFUSES: &str = "autoRejectEnabled";
const NEEDS_MIC: &str = "autoRejectRequireMic";
const LEAST_AGE: &str = "autoRejectMinAge";
const LEAST_LENGTH: &str = "autoRejectMinLength";

impl RecruitmentSettings {
    pub const NAME: &'static str = "recruitment";

    /// What the route reads.
    pub fn body(&self) -> Value {
        let is_on = |name| field_text(&self.form, name) == ON;
        let numbers = numbers_sent(&self.form, &[LEAST_AGE, LEAST_LENGTH]);
        json!({
            "recruitmentCategoryId": id_sent(&self.form, "recruitment_category_id"),
            "recruitmentLogChannelId": id_sent(&self.form, "recruitment_log_channel_id"),
            // A number left empty takes its usual value.
            "recruitmentAutoReject": {
                "enabled": is_on(REFUSES),
                "requireMic": is_on(NEEDS_MIC),
                "minAge": numbers.get(LEAST_AGE),
                "minLength": numbers.get(LEAST_LENGTH),
            },
        })
    }
}

#[async_trait]
impl RuniqueForm for RecruitmentSettings {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        for name in [REFUSES, NEEDS_MIC] {
            toggle(form, name);
        }
        for name in [LEAST_AGE, LEAST_LENGTH] {
            form.field(&NumericField::float(name));
        }
    }
}
