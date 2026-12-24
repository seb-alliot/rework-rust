//! The forms of `/dashboard/{guild_id}/birthdays`. Each tab saves its own settings,
//! under the names `guild::birthdays::settings_changes` reads, which holds their limits.
use runique::prelude::{
    serde_json::{Map, Value, json},
    *,
};

use crate::formulaires::shared::settings_parts::{
    id_sent, numbers_sent, toggle, toggles_sent, written,
};

/// The bot's own limit.
const MOST_EXTRA_MESSAGES: usize = 10;

const NUMBERS: [&str; 3] = ["announceHour", "giftCoins", "giftXp"];
const TOGGLES: [&str; 4] = ["embedEnabled", "wishButton", "dmEnabled", "memberGifts"];
const TEXTS: [&str; 5] = [
    "message",
    "groupMessage",
    "dmMessage",
    "embedColor",
    "imageUrl",
];
const IDS: [&str; 6] = [
    "channelId",
    "roleId",
    "giftRoleId",
    "giftItemId",
    "calendarChannelId",
    "reminderChannelId",
];

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct CelebrationSettings {
    pub form: Forms,
}

/// The message under which the members write their date.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct BirthdayPanel {
    pub form: Forms,
}

/// The name of the field of a message drawn along with the main one.
pub fn extra_message_field(at: usize) -> String {
    format!("extra_message_{at}")
}

/// The first number no message `written` in the page has.
pub fn free_field(written: &StrMap) -> Option<usize> {
    (0..MOST_EXTRA_MESSAGES).find(|at| !written.contains_key(&extra_message_field(*at)))
}

impl CelebrationSettings {
    pub const NAME: &'static str = "celebration";

    /// The tab `announcement`, also what is tried before it is saved.
    pub fn announcement(&self) -> Map<String, Value> {
        let mut settings = numbers_sent(&self.form, &["announceHour"]);
        settings.extend(toggles_sent(
            &self.form,
            &["embedEnabled", "wishButton", "dmEnabled"],
        ));
        settings.extend(self.ids(&["channelId"]));
        for name in TEXTS {
            settings.insert(name.to_string(), json!(written(&self.form, name)));
        }
        let messages: Vec<&str> = (0..MOST_EXTRA_MESSAGES)
            .map(|at| written(&self.form, &extra_message_field(at)))
            .filter(|message| !message.is_empty())
            .collect();
        settings.insert("extraMessages".to_string(), json!(messages));
        settings
    }

    pub fn rewards(&self) -> Map<String, Value> {
        let mut settings = numbers_sent(&self.form, &["giftCoins", "giftXp"]);
        settings.extend(toggles_sent(&self.form, &["memberGifts"]));
        settings.extend(self.ids(&["roleId", "giftRoleId", "giftItemId"]));
        settings
    }

    /// The tab `members`.
    pub fn channels(&self) -> Map<String, Value> {
        self.ids(&["calendarChannelId", "reminderChannelId"])
    }

    fn ids(&self, names: &[&str]) -> Map<String, Value> {
        names
            .iter()
            .map(|name| (ToString::to_string(&name), id_sent(&self.form, name)))
            .collect()
    }
}

impl BirthdayPanel {
    pub const NAME: &'static str = "birthday_panel";

    pub fn body(&self) -> Value {
        json!({
            "channelId": id_sent(&self.form, "channelId"),
            "text": written(&self.form, "text"),
        })
    }
}

impl FormAccess for CelebrationSettings {
    impl_form_access!();

    // Drawn by the page: its lists keep what is saved, even gone from Discord.
    fn register_fields(form: &mut Forms) {
        for name in NUMBERS {
            form.field(&NumericField::float(name));
        }
        for name in TOGGLES {
            toggle(form, name);
        }
        for name in TEXTS.into_iter().chain(IDS) {
            form.field(&TextField::plaintext(name));
        }
        for at in 0..MOST_EXTRA_MESSAGES {
            form.field(&TextField::plaintext(&extra_message_field(at)));
        }
    }
}

impl FormAccess for BirthdayPanel {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        for name in ["channelId", "text"] {
            form.field(&TextField::plaintext(name));
        }
    }
}

impl RuniqueForm for CelebrationSettings {}
impl RuniqueForm for BirthdayPanel {}
