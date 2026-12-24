//! What the bot answers about the transcripts.
use runique::prelude::*;

use pages_core::dashboard::shared::discord::discord_conversation::Conversation;

/// `/tickets/transcripts`.
#[derive(Deserialize)]
pub(super) struct ListAnswer {
    pub(super) transcripts: Vec<Summary>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Summary {
    pub(super) id: String,
    pub(super) channel_name: String,
    pub(super) start_time: Option<DateTime<Utc>>,
    pub(super) end_time: Option<DateTime<Utc>>,
    pub(super) created_at: DateTime<Utc>,
    #[serde(default)]
    pub(super) hits: Option<Hits>,
}

/// The first messages where the words are.
#[derive(Deserialize)]
pub(super) struct Hits {
    pub(super) total: i64,
    #[serde(flatten)]
    pub(super) conversation: Conversation,
}

/// `/tickets/transcripts/{id}`.
#[derive(Deserialize)]
pub(super) struct ReadAnswer {
    pub(super) transcript: Summary,
    pub(super) conversation: Conversation,
}
