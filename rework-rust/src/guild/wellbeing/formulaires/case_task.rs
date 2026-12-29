//! `POST /dashboard/{guild_id}/wellbeing/cases/{case_id}/tasks`: what the cell plans to do
//! about a case. `guild::wellbeing::case_tasks` seals its label, saves it, and holds its
//! own route to the same rules.
use runique::chrono::NaiveDateTime;
use runique::{prelude::*, translation::t};

use base_writing::sent_values::{cut_text, date_in};
use entities_support::wellbeing_case_task;
use form_shared::{
    leave_labels_to_page, sent_columns::as_typed, sent_in_camel_case, settings_parts::field_text,
};

const LONGEST: usize = 200;
const LONGEST_DATE: usize = 40;

const LABEL: &str = "label";
/// A day alone, as the page sends it, or a day and its time.
const DUE_AT: &str = "due_at";
const COLUMN_TIME: &str = "%Y-%m-%dT%H:%M:%S%.f";

#[form(schema = wellbeing_case_task, fields = [label, due_at])]
pub struct CaseTask;

impl CaseTask {
    pub const NAME: &'static str = "new_task";
    pub const NEEDS_LABEL: &'static str = "api.wellbeing_task_label_required";

    /// What is kept of the label `sent`.
    pub fn label_in(sent: &str) -> &str {
        cut_text(sent, LONGEST)
    }

    /// The day `sent`, none for what isn't one.
    pub fn due_in(sent: &str) -> Option<NaiveDateTime> {
        date_in(cut_text(sent, LONGEST_DATE))
    }

    pub fn label(&self) -> &str {
        Self::label_in(field_text(self.forms(), LABEL))
    }

    pub fn due_at(&self) -> Option<NaiveDateTime> {
        Self::due_in(field_text(self.forms(), DUE_AT))
    }
}

#[async_trait]
impl RuniqueForm for CaseTask {
    fn customize(form: &mut Forms) {
        as_typed(form, &[LABEL, DUE_AT]);
        if let Some(label) = form.field_mut(LABEL) {
            label.set_required(true, Some(t(Self::NEEDS_LABEL).as_ref()));
        }
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        if name == DUE_AT {
            // Runique refuses a day alone for this column.
            let due_at = self.due_at().map(|at| at.format(COLUMN_TIME).to_string());
            self.add_value(name, &due_at.unwrap_or_default());
        }
        true
    }
}
