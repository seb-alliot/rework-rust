//! What the bot answers about the staff's calendar.
use runique::prelude::serde_json;
use runique::prelude::*;

use pages_core::dashboard::shared::writing::translated_texts::text;

/// `/absences/calendar-data`
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Calendar {
    pub absences: Vec<Absence>,
    pub voice_sessions: Vec<VoiceSession>,
    pub meetings: Vec<Meeting>,
    pub calls: Vec<Call>,
    pub tasks: Vec<Task>,
}

/// Someone of the staff: `id` is their record's, `user_id` their Discord one.
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Person {
    pub id: String,
    pub user_id: String,
    username: Option<String>,
    display_name: Option<String>,
    pub avatar_url: Option<String>,
    pub grade: Option<String>,
    #[serde(default)]
    blacklist_entries: Vec<serde_json::Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Absence {
    pub id: String,
    pub staff_user_id: String,
    pub staff_member: Option<Person>,
    pub start_date: DateTime<Utc>,
    pub end_date: Option<DateTime<Utc>>,
    #[serde(default)]
    pub is_indefinite: bool,
    #[serde(default)]
    pub reason: String,
    #[serde(rename = "type")]
    pub kind: Option<String>,
    pub status: String,
    pub superior_user_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceSession {
    pub id: String,
    pub staff_user_id: String,
    pub staff_member: Option<Person>,
    pub joined_at: DateTime<Utc>,
    pub left_at: Option<DateTime<Utc>>,
    pub channel_name: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Meeting {
    pub id: String,
    pub title: String,
    pub description: Option<String>,
    pub scheduled_at: DateTime<Utc>,
    pub ended_at: Option<DateTime<Utc>>,
    pub timezone: Option<String>,
    pub status: String,
    #[serde(default)]
    pub reminders: Vec<Reminder>,
    #[serde(default)]
    pub presences: Vec<Presence>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Presence {
    pub staff_user_id: String,
    pub status: String,
    pub note: Option<String>,
    pub staff_member: Option<Person>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Call {
    pub id: String,
    pub title: String,
    pub description: Option<String>,
    pub scheduled_at: DateTime<Utc>,
    pub ended_at: Option<DateTime<Utc>>,
    pub creator_id: String,
    pub channel_mode: String,
    pub discord_channel_id: Option<String>,
    #[serde(default)]
    pub reminders: Vec<Reminder>,
    #[serde(default)]
    pub invitees: Vec<Invitee>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Invitee {
    pub staff_member: Option<Person>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub id: String,
    pub title: String,
    pub description: Option<String>,
    pub due_date: Option<DateTime<Utc>>,
    pub priority: String,
    pub status: String,
    pub assignee_id: String,
    pub assignee: Option<Person>,
    pub creator_id: Option<String>,
    #[serde(default)]
    pub reminders: Vec<Reminder>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reminder {
    pub id: String,
    pub message: String,
    pub target_time: DateTime<Utc>,
    #[serde(default)]
    pub fired: bool,
}

/// `/absences/planning-extras`: what the rest of the server has at a date.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Extras {
    pub items: Vec<Extra>,
    pub team_absences: Vec<TeamAbsence>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Extra {
    pub kind: String,
    pub id: String,
    pub title: String,
    pub start: DateTime<Utc>,
    pub end: Option<DateTime<Utc>>,
    pub description: Option<String>,
    /// Its page of the dashboard.
    pub href: String,
    pub external_url: Option<String>,
    #[serde(default)]
    meta: HashMap<String, serde_json::Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamAbsence {
    pub staff_name: String,
    pub start: DateTime<Utc>,
    pub end: Option<DateTime<Utc>>,
}

/// `/staff/members`
#[derive(Default, Deserialize)]
pub struct Staff {
    pub members: Vec<Person>,
}

/// `/staff/roles`
#[derive(Default, Deserialize)]
pub struct Grades {
    pub roles: Vec<Grade>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Grade {
    pub name: String,
    #[serde(default)]
    pub sort_order: i64,
}

/// `/tasks`
#[derive(Default, Deserialize)]
pub struct Tasks {
    pub tasks: Vec<Task>,
}

/// `/absences/superiors`
#[derive(Default, Deserialize)]
pub struct Superiors {
    pub superiors: Vec<Superior>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Superior {
    pub user_id: String,
    pub display_name: String,
    pub grade: Option<String>,
    pub reason: String,
}

/// `/calls/config`
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Calls {
    pub config: CallRights,
    pub can_create: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CallRights {
    pub mode: String,
    #[serde(default)]
    pub allowed_role_ids: Vec<String>,
    #[serde(default)]
    pub allowed_user_ids: Vec<String>,
}

/// `/absences/config`
#[derive(Deserialize)]
pub struct AbsenceConfig {
    config: Option<AbsenceSettings>,
}

#[derive(Deserialize)]
struct AbsenceSettings {
    metadata: Option<AbsenceMetadata>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AbsenceMetadata {
    require_approval: Option<bool>,
}

/// `/absences/ical-link`
#[derive(Deserialize)]
pub struct CalendarLink {
    pub path: String,
}

impl Person {
    pub fn name(&self) -> String {
        [&self.display_name, &self.username]
            .into_iter()
            .flatten()
            .find(|name| !name.is_empty())
            .cloned()
            .unwrap_or_else(|| text("planning_member_fallback"))
    }

    pub fn is_active(&self) -> bool {
        self.blacklist_entries.is_empty()
    }
}

/// The name of someone the bot may not have found.
pub fn name_of(person: Option<&Person>) -> String {
    person.map_or_else(|| text("planning_member_fallback"), Person::name)
}

impl AbsenceConfig {
    pub fn requires_approval(&self) -> bool {
        self.config
            .as_ref()
            .and_then(|config| config.metadata.as_ref())
            .and_then(|metadata| metadata.require_approval)
            .unwrap_or(false)
    }
}

impl Extra {
    pub fn words(&self, key: &str) -> Option<&str> {
        self.meta
            .get(key)
            .and_then(serde_json::Value::as_str)
            .filter(|value| !value.is_empty())
    }

    pub fn count(&self, key: &str) -> Option<i64> {
        self.meta.get(key).and_then(serde_json::Value::as_i64)
    }

    pub fn is(&self, key: &str) -> bool {
        self.meta.get(key).and_then(serde_json::Value::as_bool) == Some(true)
    }
}
