//! `POST /dashboard/{guild_id}/analytics/reports/save/{schedule_id}`: a scheduled report,
//! as its dialog holds it. `guild::analytics::report_schedules` judges what it says.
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

const FREQUENCY: &str = "frequency";
const TIMES: [&str; 3] = ["weekday", "monthDay", "hour"];
const SECTIONS: &str = "sections";
const CHANNEL: &str = "channelId";
const MEMBERS: &str = "userIds";
const ENABLED: &str = "enabled";

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct ReportDialog {
    pub form: Forms,
}

impl ReportDialog {
    pub const NAME: &'static str = "report_dialog";

    pub fn sent(&self) -> Value {
        let form = &self.form;
        let mut sent = numbers_sent(form, &TIMES);
        sent.insert(FREQUENCY.to_string(), json!(written(form, FREQUENCY)));
        for name in [SECTIONS, MEMBERS] {
            sent.insert(name.to_string(), json!(ids_sent(form, name)));
        }
        sent.insert(CHANNEL.to_string(), id_sent(form, CHANNEL));
        sent.extend(toggles_sent(form, &[ENABLED]));
        Value::Object(sent)
    }
}

impl FormAccess for ReportDialog {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        form.field(&TextField::plaintext(FREQUENCY));
        for name in TIMES {
            form.field(&TextField::plaintext(name));
        }
        for name in [SECTIONS, MEMBERS] {
            several_ids(form, name);
        }
        form.field(&TextField::plaintext(CHANNEL));
        toggle(form, ENABLED);
    }
}

#[async_trait]
impl RuniqueForm for ReportDialog {
    /// What the page asks for in its own words.
    async fn clean(&mut self) -> Result<(), StrMap> {
        let form = &self.form;
        let (field, why) = if ids_sent(form, SECTIONS).is_empty() {
            (SECTIONS, "dashboard.anx_rep_err_sections")
        } else if id_sent(form, CHANNEL).is_null() && ids_sent(form, MEMBERS).is_empty() {
            (CHANNEL, "dashboard.anx_alert_err_recipients")
        } else {
            return Ok(());
        };
        Err(StrMap::from([(field.to_string(), t(why).into_owned())]))
    }
}
