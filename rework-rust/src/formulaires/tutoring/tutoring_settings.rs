//! `PATCH /api/dashboard/guilds/{guild_id}/tutoring/config`: how a trial is
//! followed (`guild::tutoring::settings::configure`).
use runique::{prelude::*, translation::t};

use crate::{
    entities::tutoring_config,
    formulaires::shared::{leave_labels_to_page, sent_in_camel_case},
};

#[form(
    schema = tutoring_config,
    fields = [
        report_interval_days, reminder_days_before, min_test_days, show_vocal_activity,
        show_absences
    ]
)]
pub struct TutoringSettings;

impl TutoringSettings {
    pub const NAME: &'static str = "tutoring";
}

impl RuniqueForm for TutoringSettings {
    fn customize(form: &mut Forms) {
        let why = t("api.tutoring_days_invalid");
        for (name, least) in [
            ("report_interval_days", 1),
            // No reminder at all.
            ("reminder_days_before", 0),
            ("min_test_days", 1),
        ] {
            let mut days = NumericField::integer(name)
                .min_i64(least, &why)
                .max_i64(365, &why);
            days.set_required(true, Some(why.as_ref()));
            form.field(&days);
        }
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }
}
