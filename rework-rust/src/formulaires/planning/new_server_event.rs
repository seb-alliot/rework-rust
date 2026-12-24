//! `POST /dashboard/{guild_id}/planning/new/server_event`: an event of the server, on
//! Discord too (`guild::events::creation::create`).
use chrono::NaiveDateTime;
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use super::{plain_fields, repetition::time_sent};
use crate::formulaires::shared::settings_parts::written;

const FIELDS: [&str; 5] = ["title", "description", "location", "startTime", "endTime"];

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct NewServerEvent {
    pub form: Forms,
}

impl NewServerEvent {
    pub const NAME: &'static str = "server_event";

    /// What the route reads: a field left empty isn't sent.
    pub fn body(&self, instant: &impl Fn(NaiveDateTime) -> DateTime<Utc>) -> Value {
        let mut body = json!({
            "type": "CUSTOM",
            "createDiscordEvent": true,
            "title": written(&self.form, "title"),
            "startTime": time_sent(&self.form, "startTime", 0, instant),
            "endTime": time_sent(&self.form, "endTime", 0, instant),
        });
        for name in ["description", "location"] {
            let words = written(&self.form, name);
            if !words.is_empty() {
                body[name] = json!(words);
            }
        }
        body
    }
}

impl FormAccess for NewServerEvent {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        plain_fields(form, &FIELDS);
    }
}

#[async_trait]
impl RuniqueForm for NewServerEvent {}
