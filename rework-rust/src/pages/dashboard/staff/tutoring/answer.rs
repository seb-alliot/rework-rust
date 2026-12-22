//! What the bot answers about the tutoring, as `api/tutoring.ts` reads it.
use runique::prelude::*;

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Person {
    pub id: String,
    pub user_id: String,
    pub username: Option<String>,
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
    #[serde(default)]
    pub grade: String,
}

impl Person {
    /// As `memberName`: the shown name, the username, or the id.
    pub fn name(&self) -> String {
        [&self.display_name, &self.username]
            .into_iter()
            .flatten()
            .find(|name| !name.is_empty())
            .cloned()
            .unwrap_or_else(|| self.user_id.clone())
    }
}

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Status {
    Ongoing,
    Passed,
    Failed,
}

#[derive(Deserialize)]
pub struct Progress {
    pub total: i64,
    pub acquired: i64,
}

/// A tutoring, as the lists show it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub id: String,
    pub status: Status,
    pub end_date: Option<DateTime<Utc>>,
    pub planned_duration_days: i64,
    pub target_grade: Option<String>,
    pub hierarchy_id: Option<String>,
    pub notes: Option<String>,
    pub apprentice: Person,
    pub mentor: Option<Person>,
    pub days_elapsed: i64,
    pub progress: Progress,
    pub next_report_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub report_overdue: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rhythm {
    pub min_test_days: i64,
    pub report_interval_days: i64,
}

/// `/tutoring/overview`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    #[serde(default)]
    pub can_manage: bool,
    pub mine: Option<Summary>,
    #[serde(default)]
    pub mentoring: Vec<Summary>,
    #[serde(default)]
    pub all: Vec<Summary>,
    pub config: Rhythm,
}

/// `/tutoring/candidates`.
#[derive(Default, Deserialize)]
pub struct Candidates {
    #[serde(default)]
    pub members: Vec<Candidate>,
    #[serde(default)]
    pub hierarchies: Vec<Hierarchy>,
    #[serde(default)]
    pub grades: Vec<Grade>,
    #[serde(default)]
    pub features: Vec<Feature>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    #[serde(flatten)]
    pub person: Person,
    #[serde(default)]
    pub is_tutor: bool,
    #[serde(default)]
    pub in_tutoring: bool,
}

#[derive(Deserialize)]
pub struct Hierarchy {
    pub id: String,
    pub name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Grade {
    pub name: String,
    pub hierarchy_id: Option<String>,
}

#[derive(Deserialize)]
pub struct Feature {
    pub key: String,
    pub label: String,
}

/// `/tutoring/periods/{id}`.
#[derive(Deserialize)]
pub struct PeriodAnswer {
    pub period: Detail,
    pub role: Role,
}

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Manager,
    Mentor,
    Apprentice,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Detail {
    #[serde(flatten)]
    pub summary: Summary,
    #[serde(default)]
    pub objectives: Vec<Objective>,
    #[serde(default)]
    pub reports: Vec<Report>,
    #[serde(default)]
    pub logs: Vec<Log>,
    #[serde(default)]
    pub absences: Vec<Absence>,
    pub vocal_stats: Option<VocalStats>,
    pub missions: Option<Missions>,
    #[serde(default)]
    pub readiness: Vec<Check>,
    pub config: Rhythm,
}

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ObjectiveState {
    Unchecked,
    Known,
    Acquired,
}

#[derive(Deserialize)]
pub struct Objective {
    pub id: String,
    pub category: String,
    pub title: String,
    pub description: Option<String>,
    pub state: ObjectiveState,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ReportKind {
    Positive,
    Neutral,
    Negative,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    #[serde(rename = "type")]
    pub kind: ReportKind,
    pub content: String,
    pub created_at: DateTime<Utc>,
    pub author: Person,
}

#[derive(Deserialize)]
pub struct Log {
    pub content: String,
    pub date: DateTime<Utc>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Absence {
    pub start_date: DateTime<Utc>,
    pub end_date: Option<DateTime<Utc>>,
    #[serde(default)]
    pub is_indefinite: bool,
    #[serde(default)]
    pub reason: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VocalStats {
    pub voice_time_seconds: i64,
    pub voice_session_count: i64,
}

#[derive(Deserialize)]
pub struct Missions {
    pub list: MissionList,
    #[serde(default)]
    pub items: Vec<Mission>,
}

#[derive(Deserialize)]
pub struct MissionList {
    pub id: String,
    pub key: String,
}

#[derive(Deserialize)]
pub struct Mission {
    pub id: String,
    pub key: String,
    pub title: String,
    #[serde(default)]
    pub column: String,
    #[serde(default)]
    pub done: bool,
}

#[derive(Deserialize)]
pub struct Check {
    pub key: String,
    pub ok: bool,
    #[serde(default)]
    pub blocking: bool,
    pub value: i64,
    pub target: i64,
}

/// `/tutoring/config`.
#[derive(Deserialize)]
pub struct ConfigAnswer {
    pub config: Config,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    pub report_interval_days: i64,
    pub reminder_days_before: i64,
    pub min_test_days: i64,
}

/// `/tutoring/items`.
#[derive(Deserialize)]
pub struct Items {
    #[serde(default)]
    pub items: Vec<Item>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: String,
    pub category: String,
    pub title: String,
    pub description: Option<String>,
    #[serde(default)]
    pub sort_order: i64,
    pub hierarchy_id: Option<String>,
    pub grade: Option<String>,
    #[serde(default)]
    pub grant_role_ids: Vec<String>,
    pub grant_dashboard_section: Option<String>,
}
