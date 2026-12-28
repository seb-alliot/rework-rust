//! What the bot answers of the messages of the sanctioned.
use runique::prelude::*;

/// `/sanctions/reports/discord-messages`.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(super) struct Answer {
    pub(super) target_tag: String,
    pub(super) channels: Vec<Channel>,
    pub(super) searched_channel_count: usize,
    pub(super) failed_channel_count: usize,
    pub(super) truncated_channel_count: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Channel {
    pub(super) channel_id: String,
    pub(super) channel_name: String,
    pub(super) messages: Vec<Message>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Message {
    pub(super) id: String,
    #[serde(default)]
    pub(super) content: Option<String>,
    pub(super) created_at: DateTime<Utc>,
    #[serde(default)]
    pub(super) deleted: Option<bool>,
    #[serde(default)]
    pub(super) attachments: Vec<Attachment>,
    #[serde(default)]
    pub(super) stickers: Vec<Sticker>,
    #[serde(default)]
    pub(super) embeds: Vec<Embed>,
}

#[derive(Deserialize, Serialize)]
pub(super) struct Attachment {
    pub(super) url: String,
    #[serde(default)]
    pub(super) name: Option<String>,
    #[serde(default)]
    pub(super) kind: Option<String>,
}

#[derive(Deserialize, Serialize)]
pub(super) struct Sticker {
    pub(super) name: String,
    pub(super) url: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all(deserialize = "camelCase"))]
pub(super) struct Embed {
    #[serde(default)]
    pub(super) author_name: Option<String>,
    #[serde(default)]
    pub(super) title: Option<String>,
    #[serde(default)]
    pub(super) description: Option<String>,
    #[serde(default)]
    pub(super) footer_text: Option<String>,
    #[serde(default)]
    pub(super) fields: Vec<EmbedField>,
}

#[derive(Deserialize, Serialize)]
pub(super) struct EmbedField {
    pub(super) name: String,
    pub(super) value: String,
}

/// `/sanctions/reports/discord-transcripts`.
#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct MadeAnswer {
    pub(super) results: Vec<Transcript>,
    pub(super) errors: Vec<Refused>,
}

#[derive(Deserialize)]
pub(super) struct Transcript {
    pub(super) url: String,
}

#[derive(Deserialize)]
pub(super) struct Refused {
    pub(super) error: String,
}
