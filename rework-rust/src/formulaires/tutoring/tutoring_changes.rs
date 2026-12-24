//! `PATCH /api/dashboard/guilds/{guild_id}/tutoring/periods/{period_id}`: the
//! tutor and the aims of a trial (`guild::tutoring::tutoring_changes::change`,
//! which looks for the tutor, the pole and the modules offered).
use runique::{prelude::*, translation::t};

use crate::{
    common::sent_values::cut,
    entities::testing_period,
    formulaires::shared::{leave_labels_to_page, sent_in_camel_case},
};

const LONGEST_GRADE: usize = 80;

#[form(
    schema = testing_period,
    fields = [
        unlock_feature_keys, mentor_id, planned_duration_days, target_grade, hierarchy_id
    ]
)]
pub struct TutoringChanges;

impl TutoringChanges {
    pub const NAME: &'static str = "period";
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
