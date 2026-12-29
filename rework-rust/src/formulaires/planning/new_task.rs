//! `POST /dashboard/{guild_id}/planning/new/task`: a task, with its day or left for
//! later.
use runique::chrono::NaiveDateTime;
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use super::repetition::time_sent;
use form_shared::sent_columns::as_typed;
use form_shared::settings_parts::field_text;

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
            "title": field_text(&self.form, "title"),
            "description": field_text(&self.form, "description"),
            "priority": field_text(&self.form, "priority"),
            "dueDate": time_sent(&self.form, "dueDate", 0, instant),
            "assigneeId": field_text(&self.form, "assigneeId"),
        })
    }
}

impl FormAccess for NewTask {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        as_typed(form, &FIELDS);
    }
}

#[async_trait]
impl RuniqueForm for NewTask {}
