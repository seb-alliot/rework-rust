//! `POST /dashboard/{guild_id}/planning/new/meeting` and
//! `POST /dashboard/{guild_id}/planning/meetings/{item_id}`: a meeting, new or changed.
use runique::{
    chrono::NaiveDateTime,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::repetition::{self, time_sent, times};
use form_shared::{
    sent_columns::as_typed,
    settings_parts::{field_text, id_sent},
};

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
        field_text(&self.form, "timezone")
    }

    /// How many are planned.
    pub fn times(&self) -> u8 {
        times(&self.form)
    }

    /// What the bot reads, for the `index`th one.
    pub fn body(&self, index: u8, instant: &impl Fn(NaiveDateTime) -> DateTime<Utc>) -> Value {
        json!({
            "title": field_text(&self.form, "title"),
            "description": field_text(&self.form, "description"),
            "scheduledAt": time_sent(&self.form, "scheduledAt", index, instant),
            "endedAt": time_sent(&self.form, "endedAt", index, instant),
            "timezone": id_sent(&self.form, "timezone"),
        })
    }
}

impl FormAccess for MeetingDetails {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        as_typed(form, &FIELDS);
        as_typed(form, &repetition::FIELDS);
    }
}

#[async_trait]
impl RuniqueForm for MeetingDetails {}
