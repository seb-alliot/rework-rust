//! What an automatic answer says: one of its texts, drawn by weight, or an embed written
//! as JSON, with the names it asks for.
use runique::prelude::serde_json::{self, Value};

use base_discord::requests::messages::{Author, Embed, Mentions, Message};
use base_security::crypto::random_bytes;
use base_writing::sent_values::{is_truthy, number};
use guild_core::placeholders::without_mass_mention;

const USUAL_COLOR: u32 = 0x5865f2;

/// Whom and what the text names.
pub struct Names<'a> {
    pub user_id: &'a str,
    /// The name shown on the server.
    pub shown: &'a str,
    pub username: &'a str,
    pub server: &'a str,
    /// Without one, `{channel}` is left out.
    pub channel_id: Option<&'a str>,
}

impl Names<'_> {
    fn put_in(&self, text: &str) -> String {
        if !text.contains('{') {
            return text.to_string();
        }
        let channel = self.channel_id.map(|id| format!("<#{id}>"));
        text.replace("{user}", &format!("<@{}>", self.user_id))
            .replace("{username}", &harmless(self.shown))
            .replace("{tag}", &harmless(self.username))
            .replace("{server}", self.server)
            .replace("{channel}", &channel.unwrap_or_default())
    }
}

/// A name the member chose, which notifies neither everyone nor a role.
fn harmless(name: &str) -> String {
    without_mass_mention(name).replace("<@", "<\u{200b}@")
}

pub enum Answer {
    Text(String),
    Embed(Box<Embed>),
}

impl Answer {
    /// What the rule's `response` says this time; `None` when it says nothing.
    pub fn drawn(response: Option<&str>, names: &Names<'_>) -> Option<Self> {
        let text = one_of(response?)?;
        if text.trim().is_empty() {
            return None;
        }
        // Read before the names are put in: a quote in one of them would break it.
        Some(match embed(&text, names) {
            Some(embed) => Self::Embed(Box::new(embed)),
            None => Self::Text(names.put_in(&text)),
        })
    }

    pub(super) fn message(&self) -> Message {
        match self {
            Self::Text(text) => Message::text(text).notifying(Mentions::AsWritten),
            Self::Embed(embed) => {
                Message::embed(Embed::clone(embed)).notifying(Mentions::AsWritten)
            }
        }
    }
}

/// `[{ "message": …, "weight": … }]` for several texts, or the only one as it is.
fn one_of(response: &str) -> Option<String> {
    let Ok(Value::Array(all)) = serde_json::from_str(response) else {
        return Some(response.to_string());
    };
    if all
        .first()
        .is_none_or(|first| first.get("message").is_none())
    {
        return Some(response.to_string());
    }
    let weighted = all.iter().filter_map(|one| {
        let message = one.get("message").filter(|message| is_truthy(message))?;
        let weight = number(one.get("weight")).filter(|weight| *weight > 0.0)?;
        Some((message.as_str()?, weight))
    });
    let weighted: Vec<(&str, f64)> = weighted.collect();
    let total: f64 = weighted.iter().map(|(_, weight)| weight).sum();
    let mut left = share() * total;
    let drawn = weighted.iter().find(|(_, weight)| {
        left -= weight;
        left <= 0.0
    });
    let (message, _) = drawn.or(weighted.last())?;
    Some((*message).to_string())
}

/// From 0 to 1, drawn.
fn share() -> f64 {
    let drawn = random_bytes::<4>().map_or(0, u32::from_le_bytes);
    f64::from(drawn) / f64::from(u32::MAX)
}

/// The embed `text` writes as JSON, as Discord takes one; `None` for a plain text.
fn embed(text: &str, names: &Names<'_>) -> Option<Embed> {
    if !(text.starts_with('{') && text.ends_with('}')) {
        return None;
    }
    let written: Value = serde_json::from_str(text).ok()?;
    let said = |pointer: &str| {
        let text = written.pointer(pointer).and_then(Value::as_str);
        text.filter(|text| !text.is_empty())
            .map(|text| names.put_in(text))
    };
    let color = written.get("color").and_then(Value::as_u64);
    let fields = written.get("fields").and_then(Value::as_array);
    let field = |field: &Value| {
        let said = |name: &str| field.get(name).and_then(Value::as_str).unwrap_or_default();
        let is_beside = field.get("inline").is_some_and(is_truthy);
        let value = names.put_in(said("value"));
        (names.put_in(said("name")), value, is_beside)
    };
    Some(Embed {
        title: said("/title").unwrap_or_default(),
        url: said("/url"),
        author: said("/author/name").map(|name| Author {
            name,
            url: said("/author/url"),
        }),
        description: said("/description"),
        color: color
            .and_then(|color| u32::try_from(color).ok())
            .unwrap_or(USUAL_COLOR),
        fields: fields.into_iter().flatten().map(field).collect(),
        footer: said("/footer/text"),
        thumbnail: said("/thumbnail/url"),
        image: said("/image/url"),
        timestamp: said("/timestamp").unwrap_or_default(),
    })
}
