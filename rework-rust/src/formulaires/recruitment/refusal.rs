//! `PATCH …/recruitment/candidatures/{id}`, `reject` and `oral_fail`: why the
//! candidate isn't kept, told to them. The bot's route (`recruitment.ts`),
//! which also writes who refused (`processed_by_user_id`).
use chrono::{Datelike, Months, TimeDelta};
use runique::{prelude::*, translation::t};

use crate::{
    common::db::now,
    entities::recruitment_candidature,
    formulaires::shared::{leave_labels_to_page, sent_as},
};

const REASON: &str = "rejection_reason";

#[form(schema = recruitment_candidature, fields = [rejection_reason])]
pub struct Refusal;

impl Refusal {
    /// `save` changes the application of the address, `{candidature_id}`.
    pub const NAME: &'static str = "candidature";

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
        form.field(&TextField::textarea(REASON).rows(5));
        leave_labels_to_page(form);
        sent_as(form, REASON, "reason");
        // `oral_fail` has its own: `dashboard.recruit_oral_fail_reason_ph`.
        form.field_placeholder(REASON, &t("dashboard.recruit_reject_reason_ph"));
    }

    async fn clean(&mut self) -> Result<(), StrMap> {
        self.add_value("status", "REJECTED");
        Ok(())
    }
}
