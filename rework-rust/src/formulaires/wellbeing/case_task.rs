//! `POST /api/dashboard/guilds/{guild_id}/wellbeing/cases/{case_id}/tasks`:
//! what the cell plans to do about a case
//! (`guild::wellbeing::case_tasks::add`, which cuts and seals the label, looks
//! for the assignee in the team, and gives `case_id` and who plans it).
use runique::{prelude::*, translation::t};

use super::sealing::clean_sealed;
use crate::{
    common::sent_values::cut,
    entities::wellbeing_case_task,
    formulaires::shared::{leave_labels_to_page, sent_in_camel_case},
};

const LONGEST_ID: usize = 20;

#[form(schema = wellbeing_case_task, fields = [label, assignee_id, due_at])]
pub struct CaseTask;

impl CaseTask {
    pub const NAME: &'static str = "new_task";
}

#[async_trait]
impl RuniqueForm for CaseTask {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        if let Some(label) = form.field_mut("label") {
            let why = t("api.wellbeing_task_label_required");
            label.set_required(true, Some(why.as_ref()));
        }
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        match name {
            "label" => return clean_sealed(self, name),
            "assignee_id" => {
                let assignee = self.cleaned::<String>(name).unwrap_or_default();
                self.add_value(name, cut(&assignee, LONGEST_ID));
            }
            _ => {}
        }
        true
    }
}
