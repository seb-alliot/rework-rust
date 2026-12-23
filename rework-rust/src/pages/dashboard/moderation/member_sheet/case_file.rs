//! What the bot answers to `/members/{id}`: the sheet of a member reads some of
//! it, their detailed file the rest.
use runique::prelude::*;

use crate::pages::dashboard::security::sanctions::saved::{Report, Sanction};

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CaseFile {
    pub profile: Option<Profile>,
    pub invite: Option<Invite>,
    pub created_invites: Vec<CreatedInvite>,
    pub roles: Vec<Role>,
    pub effective_permissions: Vec<String>,
    pub sanctions: Vec<Sanction>,
    pub sanction_reports: Vec<Report>,
    pub cross_server_sanctions: ElsewhereSanctions,
    pub logs: Vec<Log>,
    pub messages_by_channel: Vec<ChannelMessages>,
    pub recent_message_count: i64,
    pub recent_log_count: i64,
    pub connections: Vec<Connection>,
    pub candidatures: Vec<Application>,
    pub linked_accounts: Vec<LinkedAccount>,
    pub cross_server_links: ElsewhereLinks,
    #[serde(rename = "isSuspectedDC")]
    pub is_suspected: bool,
    pub interaction_graph: Graph,
    pub verifications: Verifications,
    pub boost: Option<Boost>,
    pub server_tag: Option<ServerTag>,
    pub history: Vec<PastValue>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Profile {
    pub username: Option<String>,
    pub global_name: Option<String>,
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
    pub banner_url: Option<String>,
    pub accent_color: Option<u32>,
    pub locale: Option<String>,
    pub is_bot: bool,
    pub account_created_at: Option<DateTime<Utc>>,
    pub guild_joined_at: Option<DateTime<Utc>>,
    pub guild_left_at: Option<DateTime<Utc>>,
    pub first_seen_at: Option<DateTime<Utc>>,
    pub last_seen_at: Option<DateTime<Utc>>,
    pub last_message_at: Option<DateTime<Utc>>,
    pub message_count: i64,
    pub voice_time_seconds: i64,
    pub presence_status: Option<String>,
    pub pronouns: Option<String>,
    pub is_tutor: bool,
    pub staff_grade: Option<String>,
    #[serde(rename = "isSuspectedDC")]
    pub is_suspected: bool,
    pub moderator_note: Option<String>,
    pub is_on_server: bool,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Invite {
    pub code: Option<String>,
    pub inviter_id: Option<String>,
    pub inviter_tag: Option<String>,
    pub inviter_avatar_url: Option<String>,
    pub joined_at: Option<DateTime<Utc>>,
}

/// An invitation the member made, and what it brought.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CreatedInvite {
    pub code: String,
    pub source_label: Option<String>,
    pub uses: i64,
    pub joined: i64,
    pub left: i64,
    pub created_at: Option<DateTime<Utc>>,
    pub expires_at: Option<DateTime<Utc>>,
    pub is_deleted: bool,
    pub is_suspended: bool,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Role {
    pub name: String,
    pub color: Option<String>,
}

/// Their sanctions on the other servers of the bot.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ElsewhereSanctions {
    pub enabled: bool,
    pub server_count: i64,
    pub total: i64,
    pub breakdown: HashMap<String, i64>,
    pub recent: Vec<ElsewhereSanction>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ElsewhereSanction {
    #[serde(rename = "type")]
    pub kind: String,
    pub status: String,
    pub duration_seconds: Option<i64>,
    #[serde(default)]
    pub reason: Option<String>,
    pub created_at: DateTime<Utc>,
    #[serde(default)]
    pub guild_name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Log {
    pub action: String,
    #[serde(default)]
    pub module: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub details: Option<String>,
    #[serde(rename = "dateIso")]
    pub date: DateTime<Utc>,
    pub channel_id: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ChannelMessages {
    pub channel_id: String,
    pub channel_name: String,
    pub count: i64,
    pub recent_messages: Vec<ChannelMessage>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelMessage {
    pub channel_name: String,
    #[serde(default)]
    pub content: String,
    #[serde(rename = "dateIso")]
    pub date: DateTime<Utc>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Connection {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
}

/// An application to the staff.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Application {
    pub status: String,
    pub notes: Option<String>,
    pub created_at: DateTime<Utc>,
    pub oral_result: Option<String>,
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

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Boost {
    pub boosting_since: Option<DateTime<Utc>>,
    pub total_days: i64,
    pub period_count: i64,
    pub periods: Vec<BoostPeriod>,
}

#[derive(Deserialize)]
pub struct BoostPeriod {
    pub start: DateTime<Utc>,
    pub end: Option<DateTime<Utc>>,
    #[serde(default)]
    pub days: i64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ServerTag {
    pub guild_id: String,
    pub tag: String,
    pub badge_url: Option<String>,
    pub server_name: Option<String>,
}

/// A name, a picture or a description the member had or took.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PastValue {
    pub field: String,
    pub old_value: Option<String>,
    pub new_value: Option<String>,
    pub recorded_at: Option<DateTime<Utc>>,
}

impl Profile {
    pub fn name(&self) -> Option<&str> {
        [&self.display_name, &self.global_name, &self.username]
            .into_iter()
            .filter_map(|name| name.as_deref())
            .find(|name| !name.is_empty())
    }
}
