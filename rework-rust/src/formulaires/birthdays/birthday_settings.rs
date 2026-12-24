//! `PATCH /api/dashboard/guilds/{guild_id}/birthdays/config`: how birthdays are
//! celebrated (`guild::birthdays::settings_changes::write`).
use reqwest::Url;
use runique::{
    prelude::{serde_json::json, *},
    translation::{t, tf},
};

use crate::{
    common::{format::is_discord_id, sent_values::length},
    entities::birthday_config,
    formulaires::shared::{
        leave_labels_to_page, once_each, refuse, refuse_saying, sent_in_camel_case,
    },
};

const LONGEST_MESSAGE: usize = 1000;
/// Those drawn along with the main one.
const MOST_OTHER_MESSAGES: usize = 10;
const LONGEST_ADDRESS: usize = 500;
const LONGEST_ITEM_ID: usize = 64;
/// In coins as in experience.
const MOST_GIVEN: i32 = 100_000;

#[form(
    schema = birthday_config,
    fields = [
        channel_id, role_id, message, extra_messages, group_message, announce_hour,
        embed_enabled, embed_color, image_url, wish_button, dm_enabled, dm_message,
        reminder_channel_id, calendar_channel_id, gift_coins, gift_xp, gift_role_id,
        gift_item_id, member_gifts
    ]
)]
pub struct BirthdaySettings;

impl BirthdaySettings {
    pub const NAME: &'static str = "birthdays";
}

#[async_trait]
impl RuniqueForm for BirthdaySettings {
    fn customize(form: &mut Forms) {
        let why = t("api.bday_bad_hour");
        form.field(
            &NumericField::integer("announce_hour")
                .min(0.0, &why)
                .max(23.0, &why),
        );
        let why = tf("api.bday_bad_gift", &[MOST_GIVEN]);
        for name in ["gift_coins", "gift_xp"] {
            form.field(
                &NumericField::integer(name)
                    .min(0.0, &why)
                    .max(f64::from(MOST_GIVEN), &why),
            );
        }
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        let sent = self.form.fields()[name].value();
        let (is_right, why) = match name {
            // Empty takes the setting away.
            _ if sent.is_empty() => return true,
            "channel_id" | "reminder_channel_id" | "calendar_channel_id" => {
                (is_discord_id(sent), "api.bday_bad_channel")
            }
            "role_id" | "gift_role_id" => (is_discord_id(sent), "api.bday_bad_role"),
            "embed_color" => (is_color(sent), "api.bday_bad_color"),
            "image_url" => (is_picture(sent), "api.bday_bad_image"),
            "gift_item_id" => (is_item_id(sent), "api.bday_bad_item"),
            "message" | "group_message" | "dm_message" if length(sent) > LONGEST_MESSAGE => {
                let why = tf("api.bday_message_too_long", &[LONGEST_MESSAGE]);
                return refuse_saying(self.forms_mut(), name, why);
            }
            "extra_messages" => match other_messages_in(sent) {
                Ok(messages) => {
                    self.add_value(name, &json!(messages).to_string());
                    return true;
                }
                Err(why) => return refuse_saying(self.forms_mut(), name, why),
            },
            _ => return true,
        };
        if !is_right {
            return refuse(self.forms_mut(), name, why);
        }
        if name == "embed_color" {
            let color = sent.to_ascii_uppercase();
            self.add_value(name, &color);
        }
        true
    }
}

/// The messages of the list `sent`, each once; an empty one is no message. Tells
/// why they are refused.
fn other_messages_in(sent: &str) -> Result<Vec<String>, String> {
    let Ok(sent) = serde_json::from_str::<Vec<Option<String>>>(sent) else {
        return Err(t("api.bday_bad_message").into_owned());
    };
    let messages = sent.into_iter().flatten();
    let messages = messages.map(|text| text.trim().to_string());
    let messages = once_each(messages.filter(|text| !text.is_empty()));
    if messages.iter().any(|text| length(text) > LONGEST_MESSAGE) {
        return Err(tf("api.bday_message_too_long", &[LONGEST_MESSAGE]));
    }
    if messages.len() > MOST_OTHER_MESSAGES {
        return Err(tf("api.bday_too_many_messages", &[MOST_OTHER_MESSAGES]));
    }
    Ok(messages)
}

fn is_color(color: &str) -> bool {
    color.strip_prefix('#').is_some_and(|digits| {
        digits.len() == 6 && digits.bytes().all(|digit| digit.is_ascii_hexdigit())
    })
}

/// The picture Discord shows: an https address, nothing else.
fn is_picture(address: &str) -> bool {
    length(address) <= LONGEST_ADDRESS
        && Url::parse(address).is_ok_and(|address| address.scheme() == "https")
}

fn is_item_id(id: &str) -> bool {
    let is_allowed = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-');
    id.len() <= LONGEST_ITEM_ID && id.bytes().all(is_allowed)
}
