//! `POST /dashboard/{guild_id}/planning/new/task`: a task, with its day or left for
//! later.
use chrono::NaiveDateTime;
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use super::{plain_fields, repetition::time_sent};
use crate::formulaires::shared::settings_parts::written;

const FIELDS: [&str; 5] = ["title", "description", "priority", "dueDate", "assigneeId"];

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct NewTask {
    pub form: Forms,
}

impl NewTask {
    pub const NAME: &'static str = "task";

    /// What the bot reads.
    pub fn body(&self, instant: &impl Fn(NaiveDateTime) -> DateTime<Utc>) -> Value {
        json!({
            "title": written(&self.form, "title"),
            "description": written(&self.form, "description"),
            "priority": written(&self.form, "priority"),
            "dueDate": time_sent(&self.form, "dueDate", 0, instant),
            "assigneeId": written(&self.form, "assigneeId"),
        })
    }
}

impl FormAccess for NewTask {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        plain_fields(form, &FIELDS);
    }
}

#[async_trait]
impl RuniqueForm for NewTask {}
