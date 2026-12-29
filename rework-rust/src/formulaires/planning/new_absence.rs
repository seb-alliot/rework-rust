//! `POST /dashboard/{guild_id}/planning/new/absence`: when the member is away.
use runique::chrono::NaiveDateTime;
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use super::repetition::time_sent;
use form_shared::sent_columns::as_typed;
use form_shared::settings_parts::field_text;

const FIELDS: [&str; 5] = ["startDate", "endDate", "reason", "type", "superiorUserId"];

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct NewAbsence {
    pub form: Forms,
}

impl NewAbsence {
    pub const NAME: &'static str = "absence";

    /// What the bot reads, for the member `user_id`.
    pub fn body(&self, user_id: &str, instant: &impl Fn(NaiveDateTime) -> DateTime<Utc>) -> Value {
        json!({
            "staffUserId": user_id,
            "confirmIndefinite": false,
            "startDate": time_sent(&self.form, "startDate", 0, instant),
            "endDate": time_sent(&self.form, "endDate", 0, instant),
            "reason": field_text(&self.form, "reason"),
            "type": field_text(&self.form, "type"),
            "superiorUserId": field_text(&self.form, "superiorUserId"),
        })
    }
}

impl FormAccess for NewAbsence {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        as_typed(form, &FIELDS);
    }
}

#[async_trait]
impl RuniqueForm for NewAbsence {}
