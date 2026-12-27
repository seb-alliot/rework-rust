//! What the bot answers about the staff's calendar.
mod settings;

use std::borrow::Cow;

use runique::{
    prelude::{serde_json, *},
    serde::de::IgnoredAny,
};

use tools::writing::translated_texts::{decimal, text, text_with};

pub use settings::{AbsenceConfig, CalendarLink, CallRights, Calls, Superior, Superiors};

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
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Person {
    pub id: String,
    pub user_id: String,
    username: Option<String>,
    display_name: Option<String>,
    pub avatar_url: Option<String>,
    pub grade: Option<String>,
    #[serde(default)]
    blacklist_entries: Vec<IgnoredAny>,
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
    pub duration_minutes: Option<i64>,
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

/// Someone to pick in a form.
#[derive(Serialize)]
pub struct Named<'a> {
    pub id: &'a str,
    pub name: Cow<'a, str>,
}

impl Person {
    pub fn name(&self) -> Cow<'_, str> {
        [&self.display_name, &self.username]
            .into_iter()
            .flatten()
            .find(|name| !name.is_empty())
            .map_or_else(unknown, |name| Cow::Borrowed(name))
    }

    /// By their record.
    pub fn named(&self) -> Named<'_> {
        Named {
            id: &self.id,
            name: self.name(),
        }
    }

    pub fn is_active(&self) -> bool {
        self.blacklist_entries.is_empty()
    }
}

fn unknown<'a>() -> Cow<'a, str> {
    text("planning_member_fallback").into()
}

/// The name of someone the bot may not have found.
pub fn name_of(person: Option<&Person>) -> Cow<'_, str> {
    person.map_or_else(unknown, Person::name)
}

impl Extra {
    /// `Boost d'XP x1,5`
    pub fn boost_title(&self) -> String {
        let multiplier = decimal(self.decimal("multiplier").unwrap_or(1.0), 2);
        text_with("planning_xp_boost_title", &[("multiplier", &multiplier)])
    }

    pub fn words(&self, key: &str) -> Option<&str> {
        self.meta
            .get(key)
            .and_then(serde_json::Value::as_str)
            .filter(|value| !value.is_empty())
    }

    pub fn count(&self, key: &str) -> Option<i64> {
        self.meta.get(key).and_then(serde_json::Value::as_i64)
    }

    pub fn decimal(&self, key: &str) -> Option<f64> {
        self.meta.get(key).and_then(serde_json::Value::as_f64)
    }

    pub fn is(&self, key: &str) -> bool {
        self.meta.get(key).and_then(serde_json::Value::as_bool) == Some(true)
    }
}
