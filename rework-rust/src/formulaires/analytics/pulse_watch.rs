//! `POST /dashboard/{guild_id}/pulse/watch`: who to tell when the score of the server
//! drops (`guild::analytics::alerts::add`).
use runique::{
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
    translation::t,
};

use crate::formulaires::shared::settings_parts::{
    decimal, id_sent, ids_sent, numbers_sent, several_ids,
};

const THRESHOLD: &str = "threshold";
const CHANNEL: &str = "notifyChannelId";
const MEMBERS: &str = "notifyUserIds";

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct PulseWatch {
    pub form: Forms,
}

impl PulseWatch {
    pub const NAME: &'static str = "pulse_watch";

    /// What the rule takes from the form.
    pub fn sent(&self) -> Map<String, Value> {
        let mut sent = numbers_sent(&self.form, &[THRESHOLD]);
        sent.insert(CHANNEL.to_string(), id_sent(&self.form, CHANNEL));
        sent.insert(MEMBERS.to_string(), json!(ids_sent(&self.form, MEMBERS)));
        sent
    }
}

impl FormAccess for PulseWatch {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        decimal(form, THRESHOLD, 0.0, 100.0);
        form.field(&TextField::plaintext(CHANNEL));
        several_ids(form, MEMBERS);
    }
}

#[async_trait]
impl RuniqueForm for PulseWatch {
    async fn clean(&mut self) -> Result<(), StrMap> {
        if !id_sent(&self.form, CHANNEL).is_null() || !ids_sent(&self.form, MEMBERS).is_empty() {
            return Ok(());
        }
        let why = t("dashboard.pulse_watch_need_recipient").into_owned();
        Err(StrMap::from([(CHANNEL.to_string(), why)]))
    }
}
