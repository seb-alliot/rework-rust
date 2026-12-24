//! `POST /dashboard/{guild_id}/planning/new/absence`: when the member is away.
use chrono::NaiveDateTime;
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use super::{plain_fields, repetition::time_sent};
use crate::formulaires::shared::settings_parts::written;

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
            "reason": written(&self.form, "reason"),
            "type": written(&self.form, "type"),
            "superiorUserId": written(&self.form, "superiorUserId"),
        })
    }
}

impl FormAccess for NewAbsence {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        plain_fields(form, &FIELDS);
    }
}

#[async_trait]
impl RuniqueForm for NewAbsence {}
