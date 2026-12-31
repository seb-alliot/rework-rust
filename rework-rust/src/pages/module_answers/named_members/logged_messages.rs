//! The messages the bot keeps in its logs, drawn as Discord does: the names their
//! mentions stand for, and one message alone.
use runique::{
    chrono_tz::Tz,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use dashboard_frame::visit::{member_visit::Visit, server_choices};
use tools::discord::{
    discord_conversation::{Entities, LoneMessage, ShownMessage},
    discord_text::mentioned_members,
};

/// `@Name` or `#channel`, by the identifier, for the roles, the channels and the
/// members `texts` mention.
pub async fn mentioned(visit: &Visit, texts: &[&str]) -> HashMap<String, String> {
    let ids: Vec<&str> = texts
        .iter()
        .flat_map(|text| mentioned_members(text))
        .collect();
    let (members, roles, channels) = tokio::join!(
        crate::members(visit, &ids),
        server_choices::roles(visit),
        server_choices::writable_channels(visit),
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
        let Ok(entities) = Entities::deserialize(entities) else {
            return Vec::new();
        };
        let message = LoneMessage {
            id: self.id,
            author_id: self.author_id,
            author_name: self.author_name,
            author_avatar: self.author_avatar,
            is_bot: self.is_bot,
            content: self.content,
            date: self.date,
            edited_at: self.edited_at,
            files: Vec::new(),
        };
        vec![message.drawn(&entities, zone)]
    }
}
