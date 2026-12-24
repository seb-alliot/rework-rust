//! `POST /api/dashboard/guilds/{guild_id}/analytics/annotations`: a dated note
//! put on the curves (`guild::analytics::annotations`).
use runique::{
    prelude::*,
    translation::{t, tf},
};

use crate::{
    common::sent_values::length,
    entities::analytics_annotation,
    formulaires::shared::{leave_labels_to_page, refuse, refuse_saying, sent_in_camel_case},
};

/// In UTF-16 units. Past it, it is refused, never cut.
const LONGEST_LABEL: usize = 80;

#[form(schema = analytics_annotation, fields = [date_key, label])]
pub struct ChartNote;

impl ChartNote {
    pub const NAME: &'static str = "note";
}

#[async_trait]
impl RuniqueForm for ChartNote {
    fn customize(form: &mut Forms) {
        // The entity keeps the day as text.
        form.field(&DateField::new("date_key"));
        for (name, why) in [
            ("date_key", t("api.annotation_date_invalid").into_owned()),
            (
                "label",
                tf("api.annotation_label_invalid", &[LONGEST_LABEL]),
            ),
        ] {
            if let Some(field) = form.field_mut(name) {
                field.set_required(true, Some(&why));
            }
        }
        form.field_placeholder("label", &t("dashboard.anx_note_placeholder"))
            .field_attr("label", "maxlength", &LONGEST_LABEL.to_string());
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        let sent = self.form.fields()[name].value();
        match name {
            // With all its zeros: the days are compared as text.
            "date_key" if sent.len() != "YYYY-MM-DD".len() => {
                refuse(self.forms_mut(), name, "api.annotation_date_invalid")
            }
            "label" => {
                // Runs of spaces and line breaks count for one space.
                let label = sent.split_whitespace().collect::<Vec<_>>().join(" ");
                if length(&label) > LONGEST_LABEL {
                    let why = tf("api.annotation_label_invalid", &[LONGEST_LABEL]);
                    return refuse_saying(self.forms_mut(), name, why);
                }
                self.add_value(name, &label);
                true
            }
            _ => true,
        }
    }
}
