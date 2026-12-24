//! `POST /dashboard/{guild_id}/tutoring/{view}/details`: the tutor and the aims of a
//! trial (`guild::tutoring::tutoring_changes::change`, which looks for the tutor and
//! the pole).
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t};

use crate::{
    common::sent_values::cut,
    entities::testing_period,
    formulaires::shared::{
        leave_labels_to_page, sent_in_camel_case,
        settings_parts::{id_sent, written},
    },
};

const LONGEST_GRADE: usize = 80;

#[form(
    schema = testing_period,
    fields = [mentor_id, planned_duration_days, target_grade, hierarchy_id]
)]
pub struct TutoringChanges;

impl TutoringChanges {
    pub const NAME: &'static str = "period";

    /// What the route reads.
    pub fn body(&self) -> Value {
        json!({
            "mentorId": id_sent(&self.form, "mentor_id"),
            "plannedDurationDays": written(&self.form, "planned_duration_days").parse::<i64>().ok(),
            "targetGrade": id_sent(&self.form, "target_grade"),
            "hierarchyId": id_sent(&self.form, "hierarchy_id"),
        })
    }
}

#[async_trait]
impl RuniqueForm for TutoringChanges {
    fn customize(form: &mut Forms) {
        let why = t("api.tutoring_planned_days_invalid");
        let mut days = NumericField::integer("planned_duration_days")
            .min_i64(1, &why)
            .max_i64(365, &why);
        days.set_required(true, Some(why.as_ref()));
        form.field(&days);
        form.field(&TextField::plaintext("target_grade"));
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        if name == "target_grade" {
            let grade = self.cleaned::<String>(name).unwrap_or_default();
            self.add_value(name, cut(&grade, LONGEST_GRADE));
        }
        true
    }
}
