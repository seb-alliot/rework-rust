//! `POST /dashboard/{guild_id}/analytics/alerts/save/{rule_id}`: an alert, as its dialog
//! holds it. `guild::analytics::alerts` judges what it says.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use crate::formulaires::shared::settings_parts::{
    id_sent, ids_sent, numbers_sent, several_ids, toggle, toggles_sent, written,
};

const METRIC: &str = "metric";
/// Those taken as they are written.
const WORDS: [&str; 4] = ["name", METRIC, "condition", "window"];
const THRESHOLD: &str = "threshold";
const SILENCE: &str = "cooldownHours";
/// The channel that is watched.
const WATCHED: &str = "channelId";
const CHANNEL: &str = "notifyChannelId";
const MEMBERS: &str = "notifyUserIds";
const ENABLED: &str = "enabled";

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct AlertDialog {
    pub form: Forms,
}

impl AlertDialog {
    pub const NAME: &'static str = "alert_dialog";

    pub fn sent(&self) -> Value {
        let form = &self.form;
        let mut sent = numbers_sent(form, &[THRESHOLD, SILENCE]);
        for name in [THRESHOLD, SILENCE] {
            // As in JavaScript, an empty text is 0.
            sent.entry(name).or_insert_with(|| json!(0));
        }
        for name in WORDS {
            sent.insert(name.to_string(), json!(written(form, name)));
        }
        for name in [WATCHED, CHANNEL] {
            sent.insert(name.to_string(), id_sent(form, name));
        }
        sent.insert(MEMBERS.to_string(), json!(ids_sent(form, MEMBERS)));
        sent.extend(toggles_sent(form, &[ENABLED]));
        Value::Object(sent)
    }
}

impl FormAccess for AlertDialog {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        for name in WORDS {
            form.field(&TextField::plaintext(name));
        }
        for name in [THRESHOLD, SILENCE, WATCHED, CHANNEL] {
            form.field(&TextField::plaintext(name));
        }
        several_ids(form, MEMBERS);
        toggle(form, ENABLED);
    }
}

#[async_trait]
impl RuniqueForm for AlertDialog {
    /// What the page asks for in its own words.
    async fn clean(&mut self) -> Result<(), StrMap> {
        let form = &self.form;
        let is_rate = written(form, METRIC) == "channelRate";
        let (field, why) = if is_rate && id_sent(form, WATCHED).is_null() {
            (WATCHED, "dashboard.anx_alert_err_channel")
        } else if id_sent(form, CHANNEL).is_null() && ids_sent(form, MEMBERS).is_empty() {
            (CHANNEL, "dashboard.anx_alert_err_recipients")
        } else {
            return Ok(());
        };
        Err(StrMap::from([(field.to_string(), t(why).into_owned())]))
    }
}
