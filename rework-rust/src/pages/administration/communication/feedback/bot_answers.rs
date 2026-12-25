//! What the bot answers about the reports of the members.
use runique::prelude::*;

#[derive(Deserialize)]
pub(super) struct Reports {
    pub(super) feedbacks: Vec<Report>,
}

#[derive(Deserialize)]
pub(super) struct Opened {
    pub(super) feedback: Report,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Report {
    pub(super) id: String,
    pub(super) username: String,
    #[serde(rename = "type")]
    pub(super) kind: String,
    pub(super) message: String,
    pub(super) url: String,
    pub(super) guild_id: Option<String>,
    pub(super) status: String,
    pub(super) created_at: DateTime<Utc>,
    /// In the list only.
    #[serde(default, rename = "_count")]
    pub(super) count: Count,
    /// Of the open one only.
    #[serde(default)]
    pub(super) messages: Vec<Message>,
    #[serde(default)]
    pub(super) attachments: Vec<Attachment>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Attachment {
    pub(super) id: String,
    pub(super) file_name: String,
}

#[derive(Default, Deserialize)]
pub(super) struct Count {
    pub(super) messages: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Message {
    pub(super) author_name: String,
    pub(super) from_staff: bool,
    pub(super) content: String,
    pub(super) created_at: DateTime<Utc>,
}
