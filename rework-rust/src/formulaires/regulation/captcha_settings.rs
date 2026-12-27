//! `POST /dashboard/{guild_id}/regulation/verification/captcha`: the captcha of the
//! newcomers, a part of the settings of the protection against raids
//! (`guild::raid_protection::settings::change`).
use runique::prelude::{
    serde_json::{Map, Value, json},
    *,
};

use form_shared::settings_parts::{
    field_text, id_sent, ids_sent, numbers_sent, several_ids, toggle, toggles_sent,
    whole_number_field,
};

const ENABLED: &str = "captchaEnabled";
const CHOICES: [&str; 3] = ["captchaMode", "captchaVoiceLocale", "captchaFailAction"];
const PLACES: [&str; 5] = [
    "captchaChannelId",
    "captchaUnverifiedRoleId",
    "captchaVerifiedRoleId",
    "captchaLogChannelId",
    "captchaVoiceChannelId",
];
const REMINDER_DAYS: &str = "captchaReminderDays";
/// With the most each takes.
const NUMBERS: [(&str, i64); 3] = [
    ("captchaVoiceQueueLimit", 200),
    ("captchaTimeoutMinutes", 1440),
    ("captchaMaxAttempts", 10),
];

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct CaptchaSettings {
    pub form: Forms,
}

impl CaptchaSettings {
    pub const NAME: &'static str = "captcha_settings";

    pub fn settings(&self) -> Map<String, Value> {
        let form = &self.form;
        let mut settings = numbers_sent(form, &NUMBERS.map(|(name, _)| name));
        settings.extend(toggles_sent(form, &[ENABLED]));
        for name in CHOICES {
            settings.insert(name.to_string(), json!(field_text(form, name)));
        }
        for name in PLACES {
            settings.insert(name.to_string(), id_sent(form, name));
        }
        settings.insert(
            REMINDER_DAYS.to_string(),
            json!(ids_sent(form, REMINDER_DAYS)),
        );
        settings
    }
}

impl FormAccess for CaptchaSettings {
    impl_form_access!();

    // Drawn by the page: its lists keep what is saved, even gone from Discord.
    fn register_fields(form: &mut Forms) {
        toggle(form, ENABLED);
        for name in CHOICES.into_iter().chain(PLACES) {
            form.field(&TextField::plaintext(name));
        }
        several_ids(form, REMINDER_DAYS);
        for (name, most) in NUMBERS {
            whole_number_field(form, name, 1, Some(most));
        }
    }
}

impl RuniqueForm for CaptchaSettings {}
