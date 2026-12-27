//! What the bot answers about the tickets: the list, the ticket opened, who may
//! take it, the member who wrote it.
use runique::prelude::{serde_json::Value, *};

use dashboard_frame::visit::member_visit::Visit;
use guild_tickets as tickets;
use tools::{
    answers::route_answers::{query_in, read_answer},
    discord::discord_conversation::Conversation,
};

/// `GET /tickets`.
#[derive(Deserialize)]
pub(super) struct ListAnswer {
    pub(super) tickets: Vec<Row>,
    #[serde(default)]
    pub(super) config: PageConfig,
    #[serde(default)]
    pub(super) views: HashMap<String, i64>,
    #[serde(default)]
    pub(super) pagination: Pagination,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Pagination {
    pub(super) has_more: bool,
    pub(super) next_offset: Option<usize>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct PageConfig {
    pub(super) ticket_sla_first_response_minutes: Option<i64>,
    pub(super) ticket_sla_resolution_hours: Option<i64>,
    pub(super) ticket_allow_overclaim: Option<bool>,
    pub(super) ticket_overclaim_permission: Option<String>,
    pub(super) ticket_reply_profiles: Option<Vec<ReplyProfile>>,
    pub(super) ticket_types: Value,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct ReplyProfile {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) avatar_url: Option<String>,
}

/// A line of the inbox, and the start of a ticket's detail.
#[derive(Deserialize, Default, Clone)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Row {
    pub(super) id: String,
    pub(super) origin_guild_id: Option<String>,
    pub(super) user_id: String,
    pub(super) username: String,
    pub(super) reason: Option<String>,
    pub(super) status: String,
    pub(super) claimed_by_id: Option<String>,
    pub(super) claimed_by_name: Option<String>,
    pub(super) transcript_id: Option<String>,
    pub(super) created_at: Option<DateTime<Utc>>,
    pub(super) ticket_type_label: Option<String>,
    pub(super) ticket_type_id: Option<String>,
    pub(super) priority: Option<String>,
    pub(super) tags: Vec<String>,
    pub(super) last_member_message_at: Option<DateTime<Utc>>,
    pub(super) user_avatar: Option<String>,
    pub(super) sla: Option<Sla>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Sla {
    pub(super) first_response: Option<Clock>,
    pub(super) resolution: Option<Clock>,
    pub(super) worst: Option<String>,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub(super) struct Clock {
    pub(super) status: String,
    pub(super) due_at: DateTime<Utc>,
    pub(super) completed_at: Option<DateTime<Utc>>,
}

/// `GET /tickets/{id}`.
#[derive(Deserialize)]
pub(super) struct DetailAnswer {
    pub(super) ticket: Detail,
    #[serde(flatten)]
    pub(super) conversation: Conversation,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Detail {
    #[serde(flatten)]
    pub(super) row: Row,
    #[serde(default)]
    pub(super) mode: Option<String>,
    #[serde(default)]
    pub(super) channel_id: Option<String>,
    /// `DISCORD`, `WEB` or `EMAIL`.
    #[serde(default)]
    pub(super) source: String,
    #[serde(default)]
    pub(super) channel_name: Option<String>,
    #[serde(default)]
    pub(super) description: Option<String>,
    #[serde(default)]
    pub(super) reviewed_by_name: Option<String>,
    #[serde(default)]
    pub(super) rejection_reason: Option<String>,
    #[serde(default)]
    pub(super) restore_count: i64,
    /// `None`: reopened as often as asked.
    #[serde(default = "usual_reopen_max")]
    pub(super) reopen_max: Option<i64>,
    #[serde(default)]
    pub(super) deletion_locked: bool,
    #[serde(default)]
    pub(super) deletion_locked_until: Option<DateTime<Utc>>,
    #[serde(default)]
    pub(super) deletion_locked_by_name: Option<String>,
}

fn usual_reopen_max() -> Option<i64> {
    Some(3)
}

/// `/tickets/agents`.
#[derive(Deserialize)]
pub(super) struct Agents {
    pub(super) agents: Vec<Agent>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Agent {
    pub(super) id: String,
    pub(super) name: String,
    #[serde(default)]
    pub(super) open_tickets: i64,
}

/// `/tickets/macros`.
#[derive(Deserialize)]
pub(super) struct Macros {
    pub(super) macros: Vec<Macro>,
}

#[derive(Deserialize)]
pub(super) struct Macro {
    pub(super) name: String,
    pub(super) content: String,
    #[serde(default)]
    pub(super) active: Option<bool>,
}

/// `/members/{id}`: what the panel reads of it.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct MemberCase {
    pub(super) profile: Option<Profile>,
    pub(super) roles: Vec<Role>,
    pub(super) sanctions: Vec<Sanction>,
    pub(super) boost: Option<Boost>,
    pub(super) server_tag: Option<ServerTag>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Profile {
    pub(super) username: Option<String>,
    pub(super) global_name: Option<String>,
    pub(super) display_name: Option<String>,
    pub(super) avatar_url: Option<String>,
    pub(super) banner_url: Option<String>,
    pub(super) accent_color: Option<i64>,
    pub(super) account_created_at: Option<DateTime<Utc>>,
    pub(super) guild_joined_at: Option<DateTime<Utc>>,
    pub(super) pronouns: Option<String>,
    pub(super) staff_grade: Option<String>,
    pub(super) moderator_note: Option<String>,
    pub(super) is_on_server: bool,
}

#[derive(Deserialize)]
pub(super) struct Role {
    pub(super) name: String,
    #[serde(default)]
    pub(super) color: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Sanction {
    #[serde(rename = "type")]
    pub(super) kind: String,
    #[serde(default)]
    pub(super) reason: String,
    pub(super) created_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub(super) archived_at: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Boost {
    pub(super) boosting_since: Option<DateTime<Utc>>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all(deserialize = "camelCase"))]
pub(super) struct ServerTag {
    #[serde(skip_serializing)]
    pub(super) guild_id: String,
    pub(super) tag: String,
    pub(super) badge_url: Option<String>,
    /// The sheet of the server it comes from.
    #[serde(skip_deserializing)]
    pub(super) sheet: Option<String>,
}

/// `/members/{id}/summary`.
#[derive(Deserialize)]
pub(super) struct SummaryAnswer {
    pub(super) summary: Summary,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Summary {
    #[serde(default)]
    pub(super) signals: Vec<Signal>,
    pub(super) support: Support,
}

#[derive(Deserialize)]
pub(super) struct Signal {
    pub(super) label: String,
    pub(super) tone: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Support {
    pub(super) tickets: i64,
    pub(super) average_rating: Option<f64>,
}

/// `/wellbeing/status`.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct WellbeingStatus {
    pub(super) enabled: bool,
    pub(super) is_team_member: bool,
}

pub(super) async fn list_at(visit: &Visit, path: &str) -> Option<ListAnswer> {
    read_answer(async {
        tickets::handling::inbox::read(visit.engine(), visit.member.clone(), query_in(path)?).await
    })
    .await
}

/// Discord is asked for every member of the server: on a large one that lasts
/// longer than the page waits. Read apart, it still ends, and is kept for the
/// next ticket opened.
pub(super) async fn agents_of(visit: &Visit) -> Option<Agents> {
    let reading = tokio::spawn(tickets::handling::agents::read(
        visit.engine(),
        visit.member.clone(),
    ));
    read_answer(async { reading.await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR) }).await
}
