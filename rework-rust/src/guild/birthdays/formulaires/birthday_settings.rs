//! `POST /dashboard/{guild_id}/birthdays/{tab}`: how birthdays are celebrated, by tab, and
//! what is tried before it is saved. Saved by `guild::birthdays::settings_changes::save_sent`,
//! as from its JSON route. What refuses it is the key of a text the page says.
use reqwest::Url;
use runique::prelude::{
    serde_json::{self, Map, Value, json},
    *,
};

use base_writing::{format::is_discord_id, sent_values::length};
use entities_community_life::birthday_config;
use form_shared::{
    camel_case, leave_labels_to_page, once_each, sent_in_camel_case,
    settings_parts::{ON, field_text, is_saved, save_only, toggle},
};

const LONGEST_ADDRESS: usize = 500;
const LONGEST_ITEM_ID: usize = 64;

const EXTRA_MESSAGES: &str = "extra_messages";
const CALENDAR_CHANNEL: &str = "calendar_channel_id";

const TOGGLES: [&str; 4] = ["embed_enabled", "wish_button", "dm_enabled", "member_gifts"];
/// Each number, its limit and why it is refused.
const NUMBERS: [(&str, i32, &str); 3] = [
    ("announce_hour", BirthdaySettings::LAST_HOUR, BAD_HOUR),
    ("gift_coins", BirthdaySettings::MOST_GIVEN, BAD_GIFT),
    ("gift_xp", BirthdaySettings::MOST_GIVEN, BAD_GIFT),
];
/// How much faster the experience comes on the day: 0, or a multiplier.
const BOOST: &str = "gift_xp_boost";
const TEXTS: [&str; 12] = [
    "channel_id",
    "role_id",
    "message",
    EXTRA_MESSAGES,
    "group_message",
    "embed_color",
    "image_url",
    "dm_message",
    "reminder_channel_id",
    CALENDAR_CHANNEL,
    "gift_role_id",
    "gift_item_id",
];

const ANNOUNCEMENT: [&str; 11] = [
    "channel_id",
    "message",
    EXTRA_MESSAGES,
    "group_message",
    "announce_hour",
    "embed_enabled",
    "embed_color",
    "image_url",
    "wish_button",
    "dm_enabled",
    "dm_message",
];
const REWARDS: [&str; 7] = [
    "role_id",
    "gift_coins",
    "gift_xp",
    BOOST,
    "gift_role_id",
    "gift_item_id",
    "member_gifts",
];
const MEMBERS: [&str; 2] = ["reminder_channel_id", CALENDAR_CHANNEL];

const BAD_HOUR: &str = "api.bday_bad_hour";
const BAD_GIFT: &str = "api.bday_bad_gift";

#[form(
    schema = birthday_config,
    fields = [
        channel_id, role_id, message, extra_messages, group_message, announce_hour,
        embed_enabled, embed_color, image_url, wish_button, dm_enabled, dm_message,
        reminder_channel_id, calendar_channel_id, gift_coins, gift_xp, gift_xp_boost,
        gift_role_id, gift_item_id, member_gifts
    ]
)]
pub struct BirthdaySettings;

/// The name of the field of a message drawn along with the main one.
pub fn extra_message_field(at: usize) -> String {
    format!("extra_message_{at}")
}

/// The first number no message `written` in the page has.
pub fn free_field(written: &StrMap) -> Option<usize> {
    (0..BirthdaySettings::MOST_EXTRA_MESSAGES)
        .find(|at| !written.contains_key(&extra_message_field(*at)))
}

impl BirthdaySettings {
    pub const NAME: &'static str = "birthdays";
    pub const ANNOUNCEMENT: &'static str = "announcement";
    pub const LONGEST_MESSAGE: usize = 1000;
    /// Those drawn along with the main one.
    pub const MOST_EXTRA_MESSAGES: usize = 10;
    pub const LAST_HOUR: i32 = 23;
    /// In coins as in experience.
    pub const MOST_GIVEN: i32 = 100_000;
    /// As every boost of the bot (`packages/shared/src/leveling/xpBoost.ts`).
    const LEAST_BOOST: f64 = 1.1;
    pub const MOST_BOOST: f64 = 5.0;

    /// Keeps the settings of `tab`, `false` when it has none. The messages drawn along
    /// with the main one each have a field in what was `sent`; a number left empty stays
    /// as it was. After `request.form`.
    pub fn keep_tab(&mut self, tab: &str, sent: &StrMap) -> bool {
        let columns: &[&'static str] = match tab {
            Self::ANNOUNCEMENT => &ANNOUNCEMENT,
            "rewards" => &REWARDS,
            "members" => &MEMBERS,
            _ => return false,
        };
        let is_number =
            |name: &str| name == BOOST || NUMBERS.iter().any(|(number, ..)| *number == name);
        let left_empty: Vec<&str> = columns
            .iter()
            .copied()
            .filter(|name| is_number(name) && field_text(self.forms(), name).is_empty())
            .collect();
        save_only::<Self>(self.forms_mut(), |name| {
            columns.contains(&name) && !left_empty.contains(&name)
        });
        if tab == Self::ANNOUNCEMENT {
            let messages: Vec<&String> = (0..Self::MOST_EXTRA_MESSAGES)
                .filter_map(|at| sent.get(&extra_message_field(at)))
                .collect();
            self.add_value(EXTRA_MESSAGES, &json!(messages).to_string());
        }
        true
    }

    /// Why the setting `name` can't be `sent`, a text that isn't empty.
    pub fn refusal_of(name: &str, sent: &str) -> Option<&'static str> {
        let (is_right, why) = match name {
            "channel_id" | "reminder_channel_id" | CALENDAR_CHANNEL => {
                (is_discord_id(sent), "api.bday_bad_channel")
            }
            "role_id" | "gift_role_id" => (is_discord_id(sent), "api.bday_bad_role"),
            "embed_color" => (is_color(sent), "api.bday_bad_color"),
            "image_url" => (is_picture(sent), "api.bday_bad_image"),
            "gift_item_id" => (is_item_id(sent), "api.bday_bad_item"),
            "message" | "group_message" | "dm_message" => (
                length(sent) <= Self::LONGEST_MESSAGE,
                "api.bday_message_too_long",
            ),
            _ => return None,
        };
        (!is_right).then_some(why)
    }

    /// The boost `sent`, to the hundredth: 0 for none, `None` out of its limits.
    pub fn boost_in(sent: f64) -> Option<f64> {
        let boost = (sent * 100.0).round() / 100.0;
        let is_right = sent == 0.0 || (Self::LEAST_BOOST..=Self::MOST_BOOST).contains(&boost);
        is_right.then_some(boost)
    }

    /// The messages drawn along with the main one, each once; an empty one is no message.
    pub fn extra_messages_in(sent: &[&str]) -> Result<Vec<String>, &'static str> {
        let messages = sent.iter().map(|text| text.trim());
        let messages = messages.filter(|text| !text.is_empty());
        let messages = once_each(messages.map(str::to_string));
        for text in &messages {
            if let Some(why) = Self::refusal_of("message", text) {
                return Err(why);
            }
        }
        if messages.len() > Self::MOST_EXTRA_MESSAGES {
            return Err("api.bday_too_many_messages");
        }
        Ok(messages)
    }

    /// What it changes the setting `name` to: `None` when it leaves it as it is.
    pub fn id_saved(&self, name: &str) -> Option<Option<String>> {
        is_saved(self.forms(), name).then(|| self.cleaned::<String>(name))
    }

    /// What it changes, as the bot reads it.
    pub fn body(&self) -> Value {
        let form = self.forms();
        let value = |column: &str| match column {
            EXTRA_MESSAGES => {
                let messages = field_text(form, column);
                serde_json::from_str::<Value>(messages).unwrap_or_else(|_| json!([]))
            }
            _ if TOGGLES.contains(&column) => json!(field_text(form, column) == ON),
            _ if NUMBERS.iter().any(|(number, ..)| *number == column) => {
                json!(self.cleaned::<i32>(column))
            }
            BOOST => json!(self.cleaned::<f64>(column)),
            _ => json!(self.cleaned::<String>(column)),
        };
        let columns = Self::fields().unwrap_or_default().iter();
        let changed: Map<String, Value> = columns
            .filter(|column| is_saved(form, column))
            .map(|column| (camel_case(column), value(column)))
            .collect();
        Value::Object(changed)
    }

    fn refuse(&mut self, name: &str, why: &str) -> bool {
        if let Some(field) = self.forms_mut().field_mut(name) {
            field.set_error(why.to_string());
        }
        false
    }
}

#[async_trait]
impl RuniqueForm for BirthdaySettings {
    // Drawn by the page: its lists keep what is saved, even gone from Discord.
    fn customize(form: &mut Forms) {
        for (name, most, why) in NUMBERS {
            form.field(
                &NumericField::integer(name)
                    .min(0.0, why)
                    .max(f64::from(most), why),
            );
        }
        form.field(
            &NumericField::float(BOOST)
                .min(0.0, BAD_GIFT)
                .max(Self::MOST_BOOST, BAD_GIFT),
        );
        for name in TOGGLES {
            toggle(form, name);
        }
        for name in TEXTS {
            form.field(&TextField::plaintext(name));
        }
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        if !is_saved(self.forms(), name) {
            // A list that isn't saved must still read as one: empty does.
            if name == EXTRA_MESSAGES {
                self.add_value(name, "");
            }
            return true;
        }
        let sent = field_text(self.forms(), name);
        // Empty takes the setting away.
        if sent.is_empty() {
            return true;
        }
        if name == EXTRA_MESSAGES {
            let messages: Vec<String> = serde_json::from_str(sent).unwrap_or_default();
            let messages: Vec<&str> = messages.iter().map(String::as_str).collect();
            return match Self::extra_messages_in(&messages) {
                Ok(messages) => {
                    self.add_value(name, &json!(messages).to_string());
                    true
                }
                Err(why) => self.refuse(name, why),
            };
        }
        if name == BOOST {
            let boost = self.cleaned::<f64>(name).and_then(Self::boost_in);
            let Some(boost) = boost else {
                return self.refuse(name, BAD_GIFT);
            };
            self.add_value(name, &boost.to_string());
            return true;
        }
        if let Some(why) = Self::refusal_of(name, sent) {
            return self.refuse(name, why);
        }
        if name == "embed_color" {
            let color = sent.to_ascii_uppercase();
            self.add_value(name, &color);
        }
        true
    }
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
