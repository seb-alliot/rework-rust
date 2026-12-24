//! `POST /dashboard/{guild_id}/planning/new/meeting` and
//! `POST /dashboard/{guild_id}/planning/meetings/{item_id}`: a meeting, new or changed.
use chrono::NaiveDateTime;
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use super::{
    plain_fields,
    repetition::{self, time_sent, times},
};
use crate::formulaires::shared::settings_parts::{id_sent, written};

const FIELDS: [&str; 5] = ["title", "description", "scheduledAt", "endedAt", "timezone"];

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct MeetingDetails {
    pub form: Forms,
}

impl MeetingDetails {
    pub const NAME: &'static str = "meeting";

    /// The zone its times are written in; empty for the server's.
    pub fn zone(&self) -> &str {
        written(&self.form, "timezone")
    }

    /// How many are planned.
    pub fn times(&self) -> u8 {
        times(&self.form)
    }

    /// What the bot reads, for the `index`th one.
    pub fn body(&self, index: u8, instant: &impl Fn(NaiveDateTime) -> DateTime<Utc>) -> Value {
        json!({
            "title": written(&self.form, "title"),
            "description": written(&self.form, "description"),
            "scheduledAt": time_sent(&self.form, "scheduledAt", index, instant),
            "endedAt": time_sent(&self.form, "endedAt", index, instant),
            "timezone": id_sent(&self.form, "timezone"),
        })
    }
}

impl FormAccess for MeetingDetails {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        plain_fields(form, &FIELDS);
        plain_fields(form, &repetition::FIELDS);
    }
}

#[async_trait]
impl RuniqueForm for MeetingDetails {}
