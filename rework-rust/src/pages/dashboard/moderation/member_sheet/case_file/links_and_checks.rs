//! The accounts tied to the member, and what was checked.
use runique::prelude::*;

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Connection {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LinkedAccount {
    pub user_id: String,
    pub user_tag: Option<String>,
    pub avatar_url: Option<String>,
    #[serde(rename = "type")]
    pub kind: String,
    pub status: String,
}

/// The accounts linked to theirs on the other servers of the bot.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ElsewhereLinks {
    pub enabled: bool,
    pub server_count: i64,
    pub suggestions: Vec<SuggestedLink>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SuggestedLink {
    pub user_id: String,
    pub user_tag: Option<String>,
    pub avatar_url: Option<String>,
    pub present_on_guild: bool,
    pub already_linked_here: bool,
    pub server_count: i64,
    pub guilds: Vec<LinkedOn>,
    pub score: i64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LinkedOn {
    pub guild_name: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub status: String,
    pub reason: Option<String>,
}

/// Who they talk with, as `interaction_tree.js` draws it.
#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Graph {
    pub nodes: Vec<GraphNode>,
    pub edges: Vec<GraphEdge>,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct GraphNode {
    pub id: String,
    pub label: String,
    /// `user` for the member, `target` for the others.
    #[serde(rename = "type")]
    pub kind: String,
    pub avatar: Option<String>,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct GraphEdge {
    pub from: String,
    pub to: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub count: i64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Verifications {
    pub entries: Vec<Verification>,
    pub total: i64,
    pub last_requested_at: Option<DateTime<Utc>>,
    pub last_verified_at: Option<DateTime<Utc>>,
    pub has_pending: bool,
    pub cooldown_until: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Verification {
    pub status: String,
    pub requested_at: Option<DateTime<Utc>>,
    pub verified_at: Option<DateTime<Utc>>,
}
