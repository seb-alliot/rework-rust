//! `POST /dashboard/{guild_id}/recruitment/candidatures/{candidature_id}/reject` and
//! `…/fail`: why the candidate isn't kept, told to them. The bot (`recruitment.ts`)
//! writes it, with who refused.
use chrono::{Datelike, Months, TimeDelta};
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use base::common::database::db::now;
use entities_questionnaires::recruitment_candidature;
use form_shared::{leave_labels_to_page, name_field_as, settings_parts::field_text};

const REASON: &str = "rejection_reason";

#[form(schema = recruitment_candidature, fields = [rejection_reason])]
pub struct Refusal;

impl Refusal {
    pub const NAME: &'static str = "candidature";

    /// What the bot reads. `action`: `reject`, or `oral_fail` after an interview.
    pub fn body(&self, action: &str) -> Value {
        json!({ "action": action, "reason": field_text(&self.form, REASON) })
    }

    /// Before the validation: the `step` the candidate failed is the reason
    /// when none is given. They may apply again in a month.
    pub fn failed(&mut self, step: &str) {
        let reason = self.cleaned::<String>(REASON).unwrap_or_default();
        // As the bot counts it: a day the next month doesn't have goes over into
        // the one after.
        let now = now();
        let days = TimeDelta::days(i64::from(now.day0()));
        let again = now - days + Months::new(1) + days;
        self.add_value("oral_result", "FAILED")
            .add_value("oral_notes", &reason)
            .add_value(
                "reapply_after",
                &again.format("%Y-%m-%dT%H:%M:%S").to_string(),
            );
        if reason.is_empty() {
            self.add_value(REASON, &format!("{step} : non concluant"));
        }
    }
}

#[async_trait]
impl RuniqueForm for Refusal {
    fn customize(form: &mut Forms) {
        form.field(&TextField::plaintext(REASON).rows(5));
        leave_labels_to_page(form);
        name_field_as(form, REASON, "reason");
        // `oral_fail` has its own: `dashboard.recruit_oral_fail_reason_ph`.
        form.field_placeholder(REASON, &t("dashboard.recruit_reject_reason_ph"));
    }

    async fn clean(&mut self) -> Result<(), StrMap> {
        self.add_value("status", "REJECTED");
        Ok(())
    }
}
