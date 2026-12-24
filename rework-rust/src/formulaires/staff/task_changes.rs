//! `PATCH /api/dashboard/guilds/{guild_id}/tasks/{task_id}`: what changes on a
//! task (`guild::staff::tasks::change`, which looks for who is asked to do it
//! in the staff).
use runique::prelude::*;

use crate::{
    entities::staff_task,
    formulaires::shared::{leave_labels_to_page, sent_in_camel_case},
};

#[form(schema = staff_task, fields = [title, description, status, priority, due_date, assignee_id])]
pub struct TaskChanges;

impl TaskChanges {
    pub const NAME: &'static str = "task";
}

impl RuniqueForm for TaskChanges {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        // Empty, they stay as they are: `save` keeps a column that can't be.
        for name in ["title", "status", "priority", "assignee_id"] {
            form.field_required(name, false);
        }
    }
}
