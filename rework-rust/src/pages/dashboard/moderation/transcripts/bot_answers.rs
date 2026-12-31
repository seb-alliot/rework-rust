//! What the bot answers of the transcripts, under `/transcripts`.
use runique::prelude::{serde_json::Value, *};

use base_writing::sent_values::Filled;
use tools::discord::discord_conversation::Conversation;

pub const LOGS: &str = "logs";

#[derive(Deserialize)]
pub struct Listed {
    pub items: Vec<Item>,
    pub total: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: String,
    pub kind: String,
    pub title: Option<String>,
    pub channel_name: Option<String>,
    pub message_count: i64,
    pub start_time: Option<DateTime<Utc>>,
    pub end_time: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    #[serde(default)]
    pub shared: bool,
}

/// A transcript, whose `data` depends on its kind.
#[derive(Deserialize)]
pub struct Detail {
    pub meta: Meta,
    data: Value,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Meta {
    pub id: String,
    pub kind: String,
    pub title: Option<String>,
    pub message_count: i64,
    pub start_time: Option<DateTime<Utc>>,
    pub end_time: Option<DateTime<Utc>>,
    pub notes: Option<String>,
    is_copy: Option<bool>,
    copy_of_id: Option<String>,
    pub gaps: Vec<Gap>,
    pub removed_entry_ids: Vec<String>,
    pub masks: Vec<Mask>,
    /// The members renamed, whose rank gives their pseudonym.
    pub pseudonymize: Vec<String>,
    pub share: Option<SharedLink>,
}

/// What was kept before this date is no more.
#[derive(Deserialize)]
pub struct Gap {
    pub before: DateTime<Utc>,
}

#[derive(Clone, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Mask {
    pub entry_id: String,
    pub field: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SharedLink {
    pub url: String,
    pub expires_at: Option<DateTime<Utc>>,
}

/// An entry of the logs, or a message seen as one.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Entry {
    pub id: String,
    pub at: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub actor: Option<Party>,
    pub target: Option<Party>,
    pub summary: String,
    pub content: Option<String>,
    pub fields: Vec<EntryField>,
    pub deleted: bool,
    pub removed: bool,
    pub role_ids: Vec<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Party {
    pub id: Option<String>,
    name: Option<String>,
}

#[derive(Deserialize)]
pub struct EntryField {
    pub name: String,
    pub value: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct LogData {
    entries: Vec<Entry>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct MessageData {
    messages: Vec<Message>,
}

#[derive(Deserialize)]
struct Message {
    id: String,
    #[serde(default)]
    timestamp: String,
    author: Author,
    #[serde(default)]
    content: String,
    /// Put back beside the others, for a copy to restore it.
    #[serde(default)]
    removed: bool,
}

#[derive(Deserialize)]
struct Author {
    id: String,
    username: String,
    global_name: Option<String>,
}

impl Meta {
    /// An original stays as it is.
    pub fn is_copy(&self) -> bool {
        self.is_copy.unwrap_or_else(|| self.copy_of_id.is_some())
    }

    pub fn is_of_logs(&self) -> bool {
        self.kind == LOGS
    }
}

impl Party {
    pub fn shown(&self) -> &str {
        let name = self.name.filled();
        name.or(self.id.as_deref()).unwrap_or_default()
    }
}

impl Detail {
    /// `None` when they can't be read.
    pub fn entries(&self) -> Option<Vec<Entry>> {
        if self.meta.is_of_logs() {
            return read::<LogData>(&self.data).map(|data| data.entries);
        }
        let data: MessageData = read(self.messages())?;
        Some(data.messages.into_iter().map(Entry::from).collect())
    }

    pub fn conversation(&self) -> Option<Conversation> {
        read(self.messages())
    }

    /// Some hold them one level down.
    fn messages(&self) -> &Value {
        let inner = self.data.get("conversation");
        inner.filter(|held| !held.is_null()).unwrap_or(&self.data)
    }
}

impl From<Message> for Entry {
    fn from(message: Message) -> Self {
        let Author {
            id,
            username,
            global_name,
        } = message.author;
        Self {
            id: message.id,
            at: message.timestamp,
            kind: "message".to_string(),
            actor: Some(Party {
                id: Some(id),
                name: global_name
                    .filter(|name| !name.is_empty())
                    .or(Some(username)),
            }),
            summary: message.content,
            removed: message.removed,
            ..Self::default()
        }
    }
}

fn read<'a, T: Deserialize<'a>>(data: &'a Value) -> Option<T> {
    T::deserialize(data)
        .inspect_err(|error| tracing::warn!(%error, "transcription du bot illisible"))
        .ok()
}
