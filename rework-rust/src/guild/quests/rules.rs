//! When an action counts for a quest, and what the quest gives besides coins
//! and experience. The bot reads both back at each action: nothing it doesn't
//! know is kept.
use runique::prelude::serde_json::Value;
use runique::prelude::*;

use base_writing::{
    format::strings_in,
    sent_values::{at_least, cut_text, number, text},
};

const MOST_CHOICES: usize = 25;
const MOST_REWARDS: usize = 8;
const LONGEST_KEYWORD: usize = 60;
const LONGEST_MESSAGE: usize = 1500;
const LONGEST_ID: usize = 40;
const MOST_CHARACTERS: i32 = 4000;
const MOST_LEVEL_XP: i32 = 1_000_000;
const MOST_ITEMS: i32 = 1000;
/// A year.
const MOST_ROLE_HOURS: i32 = 24 * 365;

/// What an action must be to count. An empty field asks for nothing.
#[derive(Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Conditions {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub channel_ids: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub exclude_channel_ids: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub category_ids: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub role_ids: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub exclude_role_ids: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_length: Option<i32>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub keywords: Vec<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub require_attachment: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub require_link: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub require_mention: bool,
    /// From 0 for Sunday to 6.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub weekdays: Vec<i32>,
    /// Both or neither; the hours may go past midnight.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hour_from: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hour_to: Option<i32>,
}

#[derive(Serialize)]
#[serde(
    tag = "type",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields = "camelCase"
)]
pub enum Reward {
    LevelXp {
        amount: i32,
    },
    Role {
        role_id: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        duration_hours: Option<i32>,
    },
    Item {
        item_id: String,
        quantity: i32,
    },
    GiveawayEntry {
        giveaway_id: String,
    },
    Message {
        content: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        channel_id: Option<String>,
    },
}

/// The conditions to store; `None` when every action counts.
pub fn conditions(sent: &Value) -> Option<Value> {
    let conditions = read_conditions(sent);
    if conditions == Conditions::default() {
        return None;
    }
    serde_json::to_value(conditions).ok()
}

/// The conditions as they are followed; none for what isn't one.
pub fn read_conditions(sent: &Value) -> Conditions {
    let field = |name: &str| sent.get(name);
    let asks = |name: &str| field(name) == Some(&Value::Bool(true));

    let mut weekdays = weekdays(field("weekdays"));
    // All of them ask for nothing.
    if weekdays.len() == 7 {
        weekdays.clear();
    }
    let hours = at_least(field("hourFrom"), 0..=23)
        .zip(at_least(field("hourTo"), 0..=23))
        .filter(|(from, to)| from != to);
    Conditions {
        channel_ids: ids(field("channelIds")),
        exclude_channel_ids: ids(field("excludeChannelIds")),
        category_ids: ids(field("categoryIds")),
        role_ids: ids(field("roleIds")),
        exclude_role_ids: ids(field("excludeRoleIds")),
        min_length: at_least(field("minLength"), 1..=MOST_CHARACTERS),
        keywords: keywords(sent),
        require_attachment: asks("requireAttachment"),
        require_link: asks("requireLink"),
        require_mention: asks("requireMention"),
        weekdays,
        hour_from: hours.map(|(from, _)| from),
        hour_to: hours.map(|(_, to)| to),
    }
}

/// The rewards to store, without the unknown or incomplete ones; `None` when
/// none is left.
pub fn rewards(sent: &Value) -> Option<Value> {
    let rewards = read_rewards(sent);
    if rewards.is_empty() {
        return None;
    }
    serde_json::to_value(rewards).ok()
}

/// The rewards as they are given.
pub fn read_rewards(sent: &Value) -> Vec<Reward> {
    let sent = sent.as_array().into_iter().flatten();
    sent.take(MOST_REWARDS).filter_map(reward).collect()
}

fn reward(sent: &Value) -> Option<Reward> {
    let field = |name: &str| sent.get(name);
    let short_id = |name: &str| {
        let id = cut_text(text(field(name)), LONGEST_ID);
        (!id.is_empty()).then(|| id.to_string())
    };
    let discord_id = |name: &str| {
        field(name)
            .and_then(Value::as_str)
            .filter(|id| is_id(id))
            .map(str::to_string)
    };
    Some(match field("type")?.as_str()? {
        "LEVEL_XP" => Reward::LevelXp {
            amount: at_least(field("amount"), 1..=MOST_LEVEL_XP)?,
        },
        "ROLE" => Reward::Role {
            role_id: discord_id("roleId")?,
            duration_hours: at_least(field("durationHours"), 1..=MOST_ROLE_HOURS),
        },
        "ITEM" => Reward::Item {
            item_id: short_id("itemId")?,
            quantity: at_least(field("quantity"), 1..=MOST_ITEMS).unwrap_or(1),
        },
        "GIVEAWAY_ENTRY" => Reward::GiveawayEntry {
            giveaway_id: short_id("giveawayId")?,
        },
        "MESSAGE" => {
            let content = cut_text(text(field("content")), LONGEST_MESSAGE);
            if content.is_empty() {
                return None;
            }
            Reward::Message {
                content: content.to_string(),
                channel_id: discord_id("channelId"),
            }
        }
        _ => return None,
    })
}

/// The Discord identifiers of a list, each once.
fn ids(sent: Option<&Value>) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for id in sent.into_iter().flat_map(strings_in) {
        if ids.len() == MOST_CHOICES {
            break;
        }
        if is_id(id) && !ids.iter().any(|known| known == id) {
            ids.push(id.to_string());
        }
    }
    ids
}

/// Wider than `is_discord_id`: the bot keeps those a server saved already.
fn is_id(id: &str) -> bool {
    (15..=25).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_digit())
}

/// The words of `keywords`, or of `keyword`, the older field that holds them in
/// a single text.
fn keywords(sent: &Value) -> Vec<String> {
    let listed: Vec<&str> = match (sent.get("keywords"), sent.get("keyword")) {
        (Some(words @ Value::Array(_)), _) => strings_in(words).collect(),
        (_, Some(Value::String(words))) => words.split(',').collect(),
        _ => Vec::new(),
    };
    listed
        .into_iter()
        .map(|word| cut_text(word.trim(), LONGEST_KEYWORD))
        .filter(|word| !word.is_empty())
        .take(MOST_CHOICES)
        .map(str::to_string)
        .collect()
}

fn weekdays(sent: Option<&Value>) -> Vec<i32> {
    let mut weekdays = Vec::new();
    for day in sent.and_then(Value::as_array).into_iter().flatten() {
        let day = number(Some(day)).filter(|day| day.fract() == 0.0 && (0.0..=6.0).contains(day));
        if let Some(day) = day.map(|day| day as i32)
            && !weekdays.contains(&day)
        {
            weekdays.push(day);
        }
    }
    weekdays
}
