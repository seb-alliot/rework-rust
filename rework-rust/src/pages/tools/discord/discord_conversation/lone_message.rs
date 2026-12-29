//! A message drawn alone, from what the bot logged of it.
use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::{
    Entities, KeptAuthor, Known, ShownMessage,
    api_messages::{ApiAttachment, ApiMessage, ApiUser},
};

pub struct LoneMessage<'a> {
    pub id: &'a str,
    pub author_id: &'a str,
    pub author_name: &'a str,
    pub author_avatar: Option<&'a str>,
    pub is_bot: bool,
    pub content: &'a str,
    pub date: Option<DateTime<Utc>>,
    pub edited_at: Option<&'a str>,
    pub files: Vec<LoneFile>,
}

pub struct LoneFile {
    pub id: String,
    pub name: String,
    pub content_type: Option<String>,
    pub url: String,
}

impl LoneMessage<'_> {
    /// As `discord_conversation` takes it.
    pub fn drawn(self, entities: &Entities, zone: &Tz) -> ShownMessage {
        let author = KeptAuthor {
            display_name: self.author_name.to_string(),
            avatar_url: self.author_avatar.unwrap_or_default().to_string(),
            bot: self.is_bot,
            ..KeptAuthor::default()
        };
        let message = ApiMessage {
            id: self.id.to_string(),
            author: ApiUser {
                id: self.author_id.to_string(),
                username: self.author_name.to_string(),
                ..ApiUser::default()
            },
            content: self.content.to_string(),
            timestamp: self.date,
            edited_timestamp: self.edited_at.map(str::to_string),
            attachments: self.files.into_iter().map(LoneFile::attached).collect(),
            ..ApiMessage::default()
        };
        let known = Known {
            entities,
            authors: &HashMap::from([(self.author_id.to_string(), author)]),
        };
        let shown = known.show(&message, zone);
        ShownMessage {
            is_new_day: !shown.day.is_empty(),
            ..shown
        }
    }
}

impl LoneFile {
    fn attached(self) -> ApiAttachment {
        ApiAttachment {
            id: self.id,
            filename: self.name,
            content_type: self.content_type,
            proxy_url: Some(self.url.clone()),
            url: self.url,
            ..ApiAttachment::default()
        }
    }
}
