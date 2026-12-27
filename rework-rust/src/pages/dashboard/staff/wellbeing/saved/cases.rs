//! The cases, their notes, their tasks and who follows them.
use runique::prelude::*;

/// `/wellbeing/break-glass-logs`.
#[derive(Deserialize)]
pub struct EmergencyAccesses {
    pub logs: Vec<EmergencyAccess>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmergencyAccess {
    pub id: String,
    pub actor_id: String,
    pub actor_name: String,
    pub reason: String,
    /// The only member it opens the cases of, if any.
    pub subject_user_id: Option<String>,
    pub status: String,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    /// Who cut it short.
    pub ended_by_name: Option<String>,
    pub ended_at: Option<DateTime<Utc>>,
}

impl EmergencyAccess {
    /// Asked for, and still to approve or refuse.
    pub fn is_waiting(&self, now: &DateTime<Utc>) -> bool {
        self.status == "PENDING" && self.expires_at > *now
    }
}

/// `/wellbeing/cases`: the cases without what they hold, which is read one
/// case at a time.
#[derive(Deserialize)]
pub struct Cases {
    pub cases: Vec<CaseHeader>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaseHeader {
    pub id: String,
    /// `None` for someone who isn't a member of the server.
    pub subject_user_id: Option<String>,
    pub subject_name: String,
    pub title: String,
    pub category: String,
    pub severity: String,
    pub status: String,
    pub source: String,
    pub assignee_id: Option<String>,
    pub stage: Option<String>,
    #[serde(default)]
    pub tag_ids: Vec<String>,
    /// When the cell looks at it again.
    pub review_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
    pub deleted_by_name: Option<String>,
    /// Who asked to erase it from the bin before its time.
    pub purge_requested_by_id: Option<String>,
    pub purge_requested_by_name: Option<String>,
    pub purge_requested_at: Option<DateTime<Utc>>,
    /// About a member of the cell, who doesn't see it: only the list says so.
    #[serde(default)]
    pub subject_is_team_member: bool,
}

impl CaseHeader {
    pub fn is_active(&self) -> bool {
        matches!(self.status.as_str(), "OPEN" | "MONITORING")
    }

    pub fn is_closed(&self) -> bool {
        self.status == "CLOSED"
    }

    /// Reported from Discord, and nobody took it yet.
    pub fn needs_triage(&self) -> bool {
        self.is_active() && self.source == "DISCORD" && self.assignee_id.is_none()
    }

    /// The day to look at it again has come.
    pub fn is_review_due(&self, now: &DateTime<Utc>) -> bool {
        self.is_active()
            && self
                .review_at
                .is_some_and(|review| review.date_naive() <= now.date_naive())
    }
}

/// `/wellbeing/cases/{id}`: a case with what it holds. The bot writes each
/// opening in its history.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenedCase {
    pub item: CaseItem,
    /// Whether its history is whole: `ok`, `partial` or `broken`.
    pub integrity: Option<String>,
    pub assignee_absence: Option<Absence>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaseItem {
    #[serde(flatten)]
    pub header: CaseHeader,
    pub summary: String,
    pub closed_reason: Option<String>,
    #[serde(default)]
    pub notes: Vec<Note>,
    /// What was done to the case, the oldest first.
    #[serde(default)]
    pub events: Vec<Event>,
    #[serde(default)]
    pub tasks: Vec<Task>,
    #[serde(default)]
    pub attachments: Vec<Attachment>,
    /// A member of the cell of another server of the network, who reads the
    /// case from there.
    pub network_referent_id: Option<String>,
    pub network_referent_guild_id: Option<String>,
    /// Who reported it kept a code to read the cell's answers and write back,
    /// without the cell knowing who they are.
    #[serde(default)]
    pub has_tracking_code: bool,
    #[serde(default)]
    pub reporter_messages: Vec<ReporterMessage>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub id: String,
    pub author_id: String,
    pub author_name: String,
    pub content: String,
    pub created_at: DateTime<Utc>,
    /// What it said before its author corrected it.
    pub original_content: Option<String>,
    pub edited_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub actor_name: String,
    pub from_value: Option<String>,
    pub to_value: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub id: String,
    pub label: String,
    pub due_at: Option<DateTime<Utc>>,
    pub done_at: Option<DateTime<Utc>>,
    pub created_by_name: String,
}

/// A Google Drive document: the cell keeps its link only.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Attachment {
    pub id: String,
    pub label: String,
    pub url: String,
    pub added_by_name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReporterMessage {
    pub from_reporter: bool,
    pub content: String,
    pub created_at: DateTime<Utc>,
}

/// Who follows the case is away.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Absence {
    /// `None` without a date of return.
    pub until: Option<DateTime<Utc>>,
    /// Who is reminded in their place.
    pub backup_user_id: Option<String>,
}

/// `/wellbeing/team`: the members of the cell, for who writes in the cases.
#[derive(Deserialize)]
pub struct Team {
    pub members: Vec<TeamMember>,
}

#[derive(Deserialize, Serialize)]
pub struct TeamMember {
    pub id: String,
    pub name: String,
}
