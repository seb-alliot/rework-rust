//! `POST /dashboard/{guild_id}/announcement/thread/save`: the thread opened for a
//! newcomer, and the embed of its menu. The bot writes it (`PATCH /welcome-thread`).
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::as_written;
use crate::formulaires::shared::settings_parts::{id_sent, toggle, toggles_sent, written};

const TOGGLES: [&str; 4] = [
    "enabled",
    "typingEnabled",
    "inactivityDeleteEnabled",
    "menuEnabled",
];
const TEXTS: [&str; 8] = [
    "threadNameTemplate",
    "threadMode",
    "webhookName",
    "menuStyle",
    "menuPlaceholder",
    "embedTitle",
    "embedDescription",
    "embedColor",
];
const MAY_BE_NONE: [&str; 4] = [
    "channelId",
    "webhookAvatarUrl",
    "embedImageUrl",
    "embedThumbnailUrl",
];
const ARCHIVE: &str = "autoArchiveMinutes";
const IDLE_HOURS: &str = "inactivityDeleteHours";
const USUAL_IDLE_HOURS: f64 = 48.0;
/// The bot refuses anything else.
const LONGEST_IDLE_HOURS: f64 = 720.0;

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct ThreadSettings {
    pub form: Forms,
}

impl ThreadSettings {
    pub const NAME: &'static str = "thread_settings";

    /// What the bot reads.
    pub fn body(&self) -> Value {
        let form = &self.form;
        let mut body = toggles_sent(form, &TOGGLES);
        for name in TEXTS {
            body.insert(name.to_string(), json!(as_written(form, name)));
        }
        for name in MAY_BE_NONE {
            body.insert(name.to_string(), id_sent(form, name));
        }
        body.insert(
            ARCHIVE.to_string(),
            json!(written(form, ARCHIVE).parse::<i64>().ok()),
        );
        // The field takes any number: it is brought back within what the bot accepts.
        let hours = written(form, IDLE_HOURS).parse::<f64>().ok();
        let hours = hours
            .filter(|hours| hours.is_finite() && *hours != 0.0)
            .unwrap_or(USUAL_IDLE_HOURS);
        let hours = hours.round().clamp(1.0, LONGEST_IDLE_HOURS) as i64;
        body.insert(IDLE_HOURS.to_string(), json!(hours));
        Value::Object(body)
    }
}

impl FormAccess for ThreadSettings {
    impl_form_access!();

    // Drawn by the page: its lists keep what is saved, even gone from Discord.
    fn register_fields(form: &mut Forms) {
        for name in TOGGLES {
            toggle(form, name);
        }
        for name in TEXTS
            .into_iter()
            .chain(MAY_BE_NONE)
            .chain([ARCHIVE, IDLE_HOURS])
        {
            form.field(&TextField::plaintext(name));
        }
    }
}

impl RuniqueForm for ThreadSettings {}
