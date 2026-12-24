//! What the bot answers about the career of a member of the staff.
use runique::prelude::*;

use super::{
    ApiKey, CommunityProfile,
    scorecard::{Stats, Visibility},
};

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
