//! The messages the bot keeps in its logs, drawn as Discord does: the names their
//! mentions stand for, and one message alone.
use chrono_tz::Tz;
use runique::prelude::serde_json::{self, Value, json};
use runique::prelude::*;

use super::{
    discord_conversation::{Conversation, ShownMessage},
    discord_text::mentioned_members,
};
use crate::dashboard::shared::{forms::form_choices, page::member_visit::Visit};

/// `@Name` or `#channel`, by the identifier, for the roles, the channels and the
/// members `texts` mention.
pub async fn mentioned(visit: &Visit, texts: &[&str]) -> HashMap<String, String> {
    let ids: Vec<&str> = texts
        .iter()
        .flat_map(|text| mentioned_members(text))
        .collect();
    let (members, roles, channels) = tokio::join!(
        form_choices::members(visit, &ids),
        form_choices::roles(visit),
        form_choices::writable_channels(visit),
    );
    let places = roles.into_iter().chain(channels).flatten();
    members
        .into_iter()
        .map(|(id, member)| (id, format!("@{}", member.display_name)))
        .chain(places.map(|place| (place.id, place.name)))
        .collect()
}

/// The same names as `Conversation` reads them: it puts the signs.
pub fn entities(named: HashMap<String, String>) -> Value {
    let mut entities = json!({ "users": {}, "channels": {} });
    for (id, name) in named {
        // The members and the roles are written the same.
        let kind = if name.starts_with('#') {
            "channels"
        } else {
            "users"
        };
        let name = name.trim_start_matches(['#', '@']);
        entities[kind][id] = json!({ "name": name });
    }
    entities
}

/// A message as the bot logged it.
pub struct Logged<'a> {
    pub id: &'a str,
    pub author_id: &'a str,
    pub author_name: &'a str,
    pub author_avatar: Option<&'a str>,
    pub is_bot: bool,
    pub content: &'a str,
    pub date: Option<DateTime<Utc>>,
    pub edited_at: Option<&'a str>,
}

impl Logged<'_> {
    /// The message alone, as `discord_conversation` takes them; nothing for one that
    /// can't be read.
    pub fn drawn(&self, entities: &Value, zone: &Tz) -> Vec<ShownMessage> {
        let mut authors = json!({});
        authors[self.author_id] = json!({
            "displayName": self.author_name,
            "avatarUrl": self.author_avatar.unwrap_or_default(),
            "bot": self.is_bot,
        });
        serde_json::from_value::<Conversation>(json!({
            "messages": [{
                "id": self.id,
                "author": { "id": self.author_id, "username": self.author_name },
                "content": self.content,
                "timestamp": self.date,
                "edited_timestamp": self.edited_at,
            }],
            "entities": entities,
            "authors": authors,
        }))
        .map(|conversation| conversation.shown(zone))
        .unwrap_or_default()
    }
}
