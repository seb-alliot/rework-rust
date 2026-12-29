//! `POST /dashboard/{guild_id}/planning/{kind}/{item_id}/move`: a meeting, a call or a
//! task put elsewhere, or made longer.
use runique::chrono::NaiveDateTime;
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use super::repetition::time_sent;
use form_shared::sent_columns::as_typed;
use form_shared::settings_parts::field_text;

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct ItemMove {
    pub form: Forms,
}

impl ItemMove {
    pub const NAME: &'static str = "move";

    /// What a meeting and a call become.
    pub fn hours(&self, instant: &impl Fn(NaiveDateTime) -> DateTime<Utc>) -> Value {
        json!({
            "scheduledAt": time_sent(&self.form, "start", 0, instant),
            "endedAt": time_sent(&self.form, "end", 0, instant),
        })
    }

    /// What a task becomes, given to someone else when it is dropped on them.
    pub fn task(&self, instant: &impl Fn(NaiveDateTime) -> DateTime<Utc>) -> Value {
        let mut body = json!({ "dueDate": time_sent(&self.form, "start", 0, instant) });
        let assignee = field_text(&self.form, "assigneeId");
        if !assignee.is_empty() {
            body["assigneeId"] = json!(assignee);
        }
        body
    }
}

impl FormAccess for ItemMove {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        as_typed(form, &["start", "end", "assigneeId"]);
    }
}

#[async_trait]
impl RuniqueForm for ItemMove {}
