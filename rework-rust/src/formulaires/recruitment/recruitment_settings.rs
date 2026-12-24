//! `POST /dashboard/{guild_id}/recruitment/settings`: where the journal of the
//! recruitment and its interviews go (`guild::recruitment::settings::write`).
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use crate::{
    entities::guild,
    formulaires::shared::{leave_labels_to_page, sent_in_camel_case, settings_parts::id_sent},
};

#[form(schema = guild, fields = [recruitment_category_id, recruitment_log_channel_id])]
pub struct RecruitmentSettings;

impl RecruitmentSettings {
    pub const NAME: &'static str = "recruitment";

    /// What the route reads.
    pub fn body(&self) -> Value {
        json!({
            "recruitmentCategoryId": id_sent(&self.form, "recruitment_category_id"),
            "recruitmentLogChannelId": id_sent(&self.form, "recruitment_log_channel_id"),
        })
    }
}

#[async_trait]
impl RuniqueForm for RecruitmentSettings {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }
}
