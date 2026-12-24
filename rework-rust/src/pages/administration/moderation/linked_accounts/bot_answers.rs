//! What the bot answers about the linked accounts.
use runique::prelude::*;

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(super) struct Answer {
    pub(super) groups: Vec<Group>,
    pub(super) total: usize,
    pub(super) total_accounts: usize,
    /// Older links weren't read.
    pub(super) truncated: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Group {
    pub(super) accounts: Vec<Account>,
    pub(super) links: Vec<Link>,
    pub(super) guild_count: i64,
    pub(super) validated_count: usize,
    pub(super) last_linked_at: DateTime<Utc>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Account {
    pub(super) user_id: String,
    pub(super) name: Option<String>,
    pub(super) username: Option<String>,
    pub(super) avatar_url: Option<String>,
    pub(super) guild_count: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Link {
    pub(super) guild_name: String,
    pub(super) user1_id: String,
    pub(super) user2_id: String,
    #[serde(rename = "type")]
    pub(super) kind: String,
    pub(super) status: String,
    pub(super) reason: Option<String>,
    pub(super) created_at: DateTime<Utc>,
}
