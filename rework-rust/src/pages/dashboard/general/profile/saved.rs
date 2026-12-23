//! What the bot answers about a member, as `Profile.svelte` reads it.
use std::collections::HashMap;

use runique::prelude::serde_json::Value as Json;
use runique::prelude::*;

/// `GET /api/dashboard/users/{id}/profile`: the staff file, each block emptied
/// by the bot when the reader's role doesn't open it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StaffAnswer {
    pub staff_member: StaffMember,
    pub public_profile: Option<CommunityProfile>,
    #[serde(default)]
    pub api_keys: Vec<ApiKey>,
    #[serde(default)]
    pub warnings: Vec<Warning>,
    #[serde(default)]
    pub absences: Vec<Absence>,
    #[serde(default)]
    pub testing_periods: Vec<TestingPeriod>,
    #[serde(default)]
    pub activities: Vec<Activity>,
    #[serde(default)]
    pub notes_about: Vec<Note>,
    #[serde(default)]
    pub grade_history: Vec<GradeEvent>,
    #[serde(default)]
    pub stats: Stats,
    #[serde(default)]
    pub is_blacklisted: bool,
    pub blacklist_reason: Option<String>,
    pub blacklist_end_date: Option<DateTime<Utc>>,
    #[serde(default)]
    pub visibility: Visibility,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StaffMember {
    /// The line of the staff, which warnings and resignations point to.
    pub id: String,
    /// The server holding the staff: the main one of a network.
    pub guild_id: String,
    pub user_id: String,
    #[serde(default)]
    pub grade: String,
    pub joined_staff_at: Option<DateTime<Utc>>,
    pub current_role_started_at: Option<DateTime<Utc>>,
    pub username: Option<String>,
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
    #[serde(default)]
    pub is_tutor: bool,
}

/// The member as the server knows them: from the staff file, or from
/// `GET /api/public/profile/{id}` which adds the events they took part in.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommunityProfile {
    pub display_name: Option<String>,
    pub username: Option<String>,
    pub avatar: Option<String>,
    pub bio: Option<String>,
    pub message_count: Option<f64>,
    pub voice_time_seconds: Option<f64>,
    pub account_created_at: Option<DateTime<Utc>>,
    pub guild_joined_at: Option<DateTime<Utc>>,
    pub last_seen_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub roles: Vec<Role>,
    #[serde(default)]
    pub event_participations: Vec<Participation>,
}

#[derive(Deserialize)]
pub struct Role {
    pub name: String,
}

#[derive(Deserialize)]
pub struct Participation {
    pub title: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub date: Option<DateTime<Utc>>,
    pub score: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiKey {
    pub id: String,
    pub display_key: String,
    pub name: String,
    #[serde(default)]
    pub permissions: Vec<String>,
    pub last_used_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Warning {
    #[serde(default)]
    pub is_active: bool,
    pub created_at: Option<DateTime<Utc>>,
    pub reason: Option<String>,
    pub expires_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Absence {
    #[serde(rename = "type", default)]
    pub kind: String,
    #[serde(default)]
    pub status: String,
    pub reason: Option<String>,
    pub start_date: Option<DateTime<Utc>>,
    pub end_date: Option<DateTime<Utc>>,
    #[serde(default)]
    pub is_indefinite: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TestingPeriod {
    pub target_grade: Option<String>,
    #[serde(default)]
    pub status: String,
    pub start_date: Option<DateTime<Utc>>,
    pub mentor: Option<Mentor>,
    #[serde(default)]
    pub reports: Vec<MentorReport>,
}

#[derive(Deserialize)]
pub struct Mentor {
    pub username: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MentorReport {
    #[serde(rename = "type", default)]
    pub kind: String,
    pub created_at: Option<DateTime<Utc>>,
    pub content: Option<String>,
}

/// A day of the staff member's activity.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Activity {
    pub activity_date: DateTime<Utc>,
    #[serde(default)]
    pub message_count: f64,
    pub voice_minutes: Option<f64>,
}

/// What a manager wrote about the staff member.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub id: String,
    pub content: Option<String>,
    pub title: Option<String>,
    pub category: Option<String>,
    pub created_at: Option<DateTime<Utc>>,
    pub author: Option<Mentor>,
}

/// A line of the server's audit log about their grade.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GradeEvent {
    pub details: Option<String>,
    pub date_iso: Option<DateTime<Utc>>,
    pub user: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    #[serde(default)]
    pub total_messages: f64,
    #[serde(default)]
    pub total_voice_minutes: f64,
    #[serde(default)]
    pub sanctions_issued: f64,
    #[serde(default)]
    pub active_warnings: f64,
}

/// The blocks the reader's role opens.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Visibility {
    #[serde(default)]
    pub discipline: bool,
    #[serde(default)]
    pub absences: bool,
    #[serde(default)]
    pub manager_notes: bool,
    #[serde(default)]
    pub api_keys: bool,
}

/// `GET /staff/members/{id}/scorecard`.
#[derive(Deserialize)]
pub struct ScorecardAnswer {
    pub scorecard: Option<Scorecard>,
}

/// A week of the staff member's work, against the week before.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Scorecard {
    #[serde(default)]
    pub burnout_risk: bool,
    #[serde(default)]
    pub activity_drop_percent: f64,
    pub scores: Scores,
    #[serde(default)]
    pub message_count: f64,
    #[serde(default)]
    pub previous_message_count: f64,
    #[serde(default)]
    pub voice_minutes: f64,
    #[serde(default)]
    pub previous_voice_minutes: f64,
    #[serde(default)]
    pub sanctions_count: f64,
    #[serde(default)]
    pub previous_sanctions_count: f64,
    #[serde(default)]
    pub tickets_closed: f64,
    #[serde(default)]
    pub previous_tickets_closed: f64,
    #[serde(default)]
    pub meetings_attended: f64,
    #[serde(default)]
    pub previous_meetings_attended: f64,
}

/// Out of 100 each.
#[derive(Deserialize)]
pub struct Scores {
    #[serde(default)]
    pub overall: f64,
    #[serde(default)]
    pub messages: f64,
    #[serde(default)]
    pub voice: f64,
    #[serde(default)]
    pub moderation: f64,
    #[serde(default)]
    pub support: f64,
}

/// `GET /staff/resignations`.
#[derive(Deserialize)]
pub struct ResignationsAnswer {
    #[serde(default)]
    pub resignations: Vec<Resignation>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Resignation {
    pub staff_user_id: String,
    pub status: String,
    pub reason: Option<String>,
    pub created_at: Option<DateTime<Utc>>,
}

/// `GET /api/user/rank-card`: the card as saved, and what the member earned.
#[derive(Deserialize)]
pub struct RankCardAnswer {
    pub customization: Json,
    #[serde(default)]
    pub achievements: Earned,
}

#[derive(Default, Deserialize)]
pub struct Earned {
    #[serde(default)]
    pub unlocked: Vec<Unlocked>,
    /// How far the member is on each measure an achievement counts.
    #[serde(default)]
    pub metrics: HashMap<String, f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Unlocked {
    pub id: String,
    #[serde(default)]
    pub granted_by_staff: bool,
}

/// A text the bot may leave out, or leave empty.
pub fn filled(text: &Option<String>) -> Option<&str> {
    text.as_deref().filter(|text| !text.trim().is_empty())
}
