//! What the bot answers about a member, as `Profile.svelte` reads it.
mod scorecard;
mod staff_file;

use std::collections::HashMap;

use runique::prelude::{serde_json::Value as Json, *};

pub use scorecard::{Scorecard, ScorecardAnswer};
pub use staff_file::{
    Absence, Activity, GradeEvent, MentorReport, Note, Resignation, ResignationsAnswer,
    StaffAnswer, StaffMember, TestingPeriod, Warning,
};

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
