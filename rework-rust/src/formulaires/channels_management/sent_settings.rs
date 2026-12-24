//! `POST /dashboard/{guild_id}/channels-management/{tab}` and its rules and panels
//! of threads: what a tab saves. By hand, and as one JSON: the settings are nested, and
//! hold the tree of conditions its script builds. The rows of its lists are forms of
//! their own. The bot, which applies the settings on Discord, checks each value.
use runique::{
    prelude::{
        serde_json::{Map, Value},
        *,
    },
    translation::t,
};

/// The field `sent_settings.js` fills with those of the page.
const CHANGES: &str = "changes";

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct SentSettings {
    pub form: Forms,
}

impl SentSettings {
    pub const NAME: &'static str = "channel_settings";

    /// Once validated: what to hand over.
    pub fn settings(&self) -> Map<String, Value> {
        match self.cleaned::<Value>(CHANGES) {
            Some(Value::Object(settings)) => settings,
            _ => Map::new(),
        }
    }
}

impl FormAccess for SentSettings {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        form.field(&JSONField::new(CHANGES));
    }
}

#[async_trait]
impl RuniqueForm for SentSettings {
    async fn clean(&mut self) -> Result<(), StrMap> {
        if !self.settings().is_empty() {
            return Ok(());
        }
        let why = t("dashboard.api_err_tv_payload_invalid").into_owned();
        Err(StrMap::from([(CHANGES.to_string(), why)]))
    }
}
