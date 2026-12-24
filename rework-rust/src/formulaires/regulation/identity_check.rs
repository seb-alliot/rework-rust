//! The sign-in with Discord that finds the members with two accounts, shown by the
//! page of the rules and by Security > Multi-accounts, which adds what the warns
//! trigger (`guild::members::security_verification::change`).
use runique::prelude::{
    serde_json::{Map, Value, json},
    *,
};

use crate::formulaires::shared::settings_parts::{
    id_sent, numbers_sent, toggle, toggles_sent, written,
};

const TOGGLES: [&str; 4] = [
    "verificationEnabled",
    "verificationOnJoin",
    "verificationSaveIp",
    "verificationSaveDevice",
];
const TEXTS: [&str; 7] = [
    "verificationMode",
    "verificationAction",
    "verificationLevelCommand",
    "verificationLevelJoin",
    "verificationEmbedTitle",
    "verificationEmbedDesc",
    "verificationEmbedColor",
];
const PLACES: [&str; 4] = [
    "verificationChannelId",
    "verificationRoleId",
    "verificationLogChannelId",
    "verificationFallbackChannelId",
];

const WARN_TOGGLES: [&str; 4] = [
    "countArchivedInWarnScore",
    "warnWeightingEnabled",
    "wordStatsEnabled",
    "banHygieneEnabled",
];
const WARN_TEXTS: [&str; 2] = ["verificationWarnAutoMode", "verificationWarnReason"];
/// Left empty, there is none.
const LIMITS: [&str; 3] = [
    "verificationWarnThreshold",
    "warnAutoArchiveDays",
    "warnDecayDays",
];
const WEIGHT: &str = "automodWarnWeight";

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct IdentityCheck {
    pub form: Forms,
}

impl IdentityCheck {
    pub const NAME: &'static str = "identity_check";

    /// `with_warns`: with what the warns trigger, which the page of the rules doesn't
    /// show.
    pub fn settings(&self, with_warns: bool) -> Map<String, Value> {
        let form = &self.form;
        let mut settings = toggles_sent(form, &TOGGLES);
        for name in TEXTS {
            settings.insert(name.to_string(), json!(written(form, name)));
        }
        for name in PLACES {
            settings.insert(name.to_string(), id_sent(form, name));
        }
        if with_warns {
            settings.extend(toggles_sent(form, &WARN_TOGGLES));
            settings.extend(numbers_sent(form, &[WEIGHT]));
            for name in WARN_TEXTS {
                settings.insert(name.to_string(), json!(written(form, name)));
            }
            for name in LIMITS {
                let limit = numbers_sent(form, &[name]).remove(name);
                settings.insert(name.to_string(), limit.unwrap_or(Value::Null));
            }
        }
        settings
    }
}

impl FormAccess for IdentityCheck {
    impl_form_access!();

    // Drawn by the page: its lists keep what is saved, even gone from Discord.
    fn register_fields(form: &mut Forms) {
        for name in TOGGLES.into_iter().chain(WARN_TOGGLES) {
            toggle(form, name);
        }
        for name in TEXTS.into_iter().chain(PLACES).chain(WARN_TEXTS) {
            form.field(&TextField::plaintext(name));
        }
        for name in LIMITS.into_iter().chain([WEIGHT]) {
            form.field(&NumericField::integer(name));
        }
    }
}

impl RuniqueForm for IdentityCheck {}
