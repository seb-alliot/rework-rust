//! `POST /dashboard/{guild_id}/tutoring/programs/rhythm`: how a trial is followed
//! (`guild::tutoring::settings::configure`). Each length is sent alone, as soon as it
//! is changed.
use runique::prelude::serde_json::{Map, Value, json};
use runique::{prelude::*, translation::t};

use crate::{
    entities::tutoring_config,
    formulaires::shared::{leave_labels_to_page, sent_in_camel_case, settings_parts::written},
};

/// The lengths, in days: as the route reads them, their column, and the least.
const LENGTHS: [(&str, &str, i64); 3] = [
    ("reportIntervalDays", "report_interval_days", 1),
    // No reminder at all.
    ("reminderDaysBefore", "reminder_days_before", 0),
    ("minTestDays", "min_test_days", 1),
];

#[form(
    schema = tutoring_config,
    fields = [report_interval_days, reminder_days_before, min_test_days]
)]
pub struct TutoringSettings;

impl TutoringSettings {
    pub const NAME: &'static str = "tutoring_rhythm";

    /// The lengths sent.
    pub fn body(&self) -> Value {
        let mut body = Map::new();
        for (sent, column, _) in LENGTHS {
            if let Ok(days) = written(&self.form, column).parse::<i64>() {
                body.insert(sent.to_string(), json!(days));
            }
        }
        Value::Object(body)
    }
}

impl RuniqueForm for TutoringSettings {
    fn customize(form: &mut Forms) {
        let why = t("api.tutoring_days_invalid");
        for (_, column, least) in LENGTHS {
            let days = NumericField::integer(column)
                .min_i64(least, &why)
                .max_i64(365, &why);
            form.field(&days);
        }
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }
}
