//! What the bot answers about the follow-up cell, as its routes of
//! `/wellbeing` write it.
use runique::prelude::*;

/// `/wellbeing/status`: what the member is to the cell, and where it stands.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub enabled: bool,
    pub is_team_member: bool,
    pub is_director: bool,
    /// The owner of the server, who alone picks who is in the cell.
    pub can_configure: bool,
    pub has_case_access: bool,
    /// Under an emergency access, the direction reads without writing.
    pub can_write_cases: bool,
    pub break_glass_expires_at: Option<DateTime<Utc>>,
    /// The member's own emergency access, to end it.
    pub break_glass_log_id: Option<String>,
    pub access_review_due: bool,
    /// The cell is turned off at that date, as its owner asked.
    pub dissolution_at: Option<DateTime<Utc>>,
    pub dissolution_by_name: Option<String>,
    /// An emergency access waits for a second person to approve it.
    pub break_glass_approval: bool,
    /// The members report to the cell from Discord.
    pub report_enabled: bool,
    /// The steps the cell added between the statuses; none for who doesn't
    /// read the cases.
    #[serde(default)]
    pub board_columns: Vec<Stage>,
    /// `None` for who doesn't read the cases.
    pub customization: Option<Customization>,
}

/// A step of the cell's own: a case put there keeps its status.
#[derive(Deserialize, Serialize, Clone)]
pub struct Stage {
    pub id: String,
    pub label: String,
}

/// What the cell set for itself, written as the bot sends it and takes it back.
#[derive(Deserialize, Serialize, Default, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Customization {
    /// The usual ones while the cell wrote none.
    #[serde(default)]
    pub categories: Vec<Category>,
    #[serde(default)]
    pub tags: Vec<Named>,
    /// What the cell does when a case turns critical: its own steps, or the
    /// bot's while it wrote none.
    #[serde(default)]
    pub crisis_tasks: Vec<CrisisTask>,
    /// The steps are the bot's.
    #[serde(default)]
    pub crisis_default: bool,
    /// Tasks the cell adds to a case in one go.
    #[serde(default)]
    pub task_plans: Vec<TaskPlan>,
    /// Texts the cell starts a note from.
    #[serde(default)]
    pub note_templates: Vec<NoteTemplate>,
}

/// `template`: the outline of the summary of a case filed under it; `plan_id`:
/// the plan of tasks such a case starts with.
#[derive(Deserialize, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Category {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub template: String,
    #[serde(default)]
    pub plan_id: Option<String>,
}

#[derive(Deserialize, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct CrisisTask {
    pub label: String,
    pub due_hours: i64,
}

#[derive(Deserialize, Serialize, Clone)]
pub struct NoteTemplate {
    #[serde(default)]
    pub id: String,
    pub label: String,
    pub text: String,
}

#[derive(Deserialize, Serialize, Clone)]
pub struct TaskPlan {
    pub id: String,
    pub label: String,
    pub tasks: Vec<PlanTask>,
}

/// `due_days`: how long after the plan is applied, if the task has a date.
#[derive(Deserialize, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct PlanTask {
    pub label: String,
    pub due_days: Option<i64>,
}

/// `/wellbeing/customization/sources`: the cells of the network whose words
/// may be taken, with how many of each they have.
#[derive(Deserialize)]
pub struct CustomSources {
    pub sources: Vec<CustomSource>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomSource {
    pub guild_id: String,
    pub guild_name: String,
    pub counts: CustomCounts,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomCounts {
    #[serde(default)]
    pub categories: i64,
    #[serde(default)]
    pub tags: i64,
    #[serde(default)]
    pub crisis_tasks: i64,
    #[serde(default)]
    pub task_plans: i64,
    #[serde(default)]
    pub note_templates: i64,
}

#[derive(Deserialize, Serialize, Clone)]
pub struct Named {
    pub id: String,
    pub label: String,
}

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

/// `/wellbeing/resources`: where the cell sends who needs help.
#[derive(Deserialize)]
pub struct Resources {
    pub resources: Vec<Resource>,
}

/// A number, a link, a word about them; `locale`: the only language it is for.
#[derive(Deserialize, Serialize, Default)]
pub struct Resource {
    pub label: String,
    pub phone: Option<String>,
    pub url: Option<String>,
    pub description: Option<String>,
    pub locale: Option<String>,
}

/// `/wellbeing/report-panel/templates`: the texts of the message the cell
/// leaves in a channel.
#[derive(Deserialize)]
pub struct PanelTexts {
    pub templates: Vec<PanelText>,
}

#[derive(Deserialize)]
pub struct PanelText {
    pub id: String,
    pub text: String,
}

/// `/wellbeing/team`: the members of the cell, for who writes in the cases.
#[derive(Deserialize)]
pub struct Team {
    pub members: Vec<TeamMember>,
}

#[derive(Deserialize)]
pub struct TeamMember {
    pub id: String,
    pub name: String,
}

/// `/wellbeing/signals`: the messages where the bot saw words of distress,
/// which the cell hasn't looked at yet.
#[derive(Deserialize)]
pub struct DistressSignals {
    pub signals: Vec<DistressSignal>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DistressSignal {
    pub id: String,
    pub user_id: String,
    pub user_name: String,
    pub url: String,
    pub created_at: DateTime<Utc>,
}

/// `/wellbeing/network/cases`: the cases of other servers entrusted to the
/// member, without what they hold.
#[derive(Deserialize)]
pub struct EntrustedCases {
    pub cases: Vec<EntrustedCase>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EntrustedCase {
    pub id: String,
    pub guild_name: String,
    pub title: String,
    pub category: String,
    pub severity: String,
    pub status: String,
}

/// `/wellbeing/network/cases/{id}`: what its referent reads.
#[derive(Deserialize)]
pub struct EntrustedAnswer {
    pub item: EntrustedItem,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EntrustedItem {
    pub id: String,
    pub subject_name: String,
    pub summary: String,
    #[serde(default)]
    pub notes: Vec<NetworkNote>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkNote {
    pub author_name: String,
    pub content: String,
    pub created_at: DateTime<Utc>,
}

/// `/wellbeing/network/pool`: the members of the other cells of the network a
/// case may be entrusted to. Not `available` out of a network, or while the
/// cell doesn't share with it.
#[derive(Deserialize)]
pub struct NetworkPool {
    pub available: bool,
    #[serde(default)]
    pub candidates: Vec<NetworkMember>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkMember {
    pub user_id: String,
    pub guild_id: String,
    pub name: String,
    pub guild_name: String,
    /// The cases they follow already.
    pub active: i64,
}

/// `/wellbeing/profiles`: who has a file of notes, without the viewer's own.
#[derive(Deserialize)]
pub struct Profiles {
    pub profiles: Vec<ProfileHeader>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileHeader {
    pub subject_user_id: String,
    pub subject_name: String,
    pub subject_left_at: Option<DateTime<Utc>>,
    pub note_count: usize,
    /// When the next of their notes is erased.
    pub next_expiry: Option<DateTime<Utc>>,
    #[serde(default)]
    pub tag_ids: Vec<String>,
}

/// `/wellbeing/profiles/{id}`: `None` until a first note is written. The bot
/// writes each opening down.
#[derive(Deserialize)]
pub struct OpenedProfile {
    pub profile: Option<Profile>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub subject_name: String,
    pub subject_left_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub tag_ids: Vec<String>,
    pub notes: Vec<ProfileNote>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileNote {
    pub id: String,
    pub author_id: String,
    pub author_name: String,
    pub content: String,
    /// About health or private life: kept less long, and out of sight until
    /// asked for.
    pub sensitive: bool,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub extended_at: Option<DateTime<Utc>>,
    pub extended_by_name: Option<String>,
    pub extended_reason: Option<String>,
}

/// The cell in figures, as the bot counts them: nothing a case holds.
#[derive(Deserialize)]
pub struct Review {
    pub stats: CaseFigures,
    #[serde(default)]
    pub load: Vec<ReferentLoad>,
    pub profiles: Option<FileFigures>,
    /// The active cases in each step the cell added.
    #[serde(default)]
    pub stages: Vec<Counted>,
    /// The active cases under each tag of the cell.
    #[serde(default)]
    pub tags: Vec<Counted>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaseFigures {
    pub opened_last30: i64,
    pub closed_last30: i64,
    pub active: i64,
    pub critical_unassigned: i64,
    /// By category id, in the order the bot met them.
    #[serde(deserialize_with = "in_the_order_sent")]
    pub active_by_category: Vec<(String, i64)>,
    /// By reason; `UNSPECIFIED` for the cases closed without one.
    #[serde(default)]
    pub closed_by_reason: HashMap<String, i64>,
    /// From a report sent on Discord to its first referent.
    pub median_triage_hours: Option<i64>,
    pub months: Vec<MonthFigures>,
}

/// `month`: `2026-12`.
#[derive(Deserialize)]
pub struct MonthFigures {
    pub month: String,
    pub opened: i64,
    pub closed: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReferentLoad {
    pub user_id: String,
    pub active: i64,
    pub critical: i64,
    pub overloaded: bool,
}

/// The files of notes: numbers only.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileFigures {
    pub people: i64,
    pub notes: i64,
    pub sensitive: i64,
    pub expiring_soon: i64,
}

#[derive(Deserialize)]
pub struct Counted {
    pub label: String,
    pub count: i64,
}

/// A JSON object as its pairs, in the order they were written.
fn in_the_order_sent<'de, D>(deserializer: D) -> Result<Vec<(String, i64)>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    struct Pairs;
    impl<'de> serde::de::Visitor<'de> for Pairs {
        type Value = Vec<(String, i64)>;

        fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
            formatter.write_str("an object of counts")
        }

        fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
        where
            A: serde::de::MapAccess<'de>,
        {
            let mut pairs = Vec::with_capacity(map.size_hint().unwrap_or_default());
            while let Some(pair) = map.next_entry()? {
                pairs.push(pair);
            }
            Ok(pairs)
        }
    }
    deserializer.deserialize_map(Pairs)
}

/// `/wellbeing/config`: the settings of the cell, for its owner.
#[derive(Deserialize)]
pub struct SavedConfig {
    pub config: Config,
}

/// A field the bot leaves out is at its most careful value.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "yes")]
    pub require_reason: bool,
    #[serde(default)]
    pub team_user_ids: Vec<String>,
    #[serde(default)]
    pub team_role_ids: Vec<String>,
    #[serde(default)]
    pub director_user_ids: Vec<String>,
    #[serde(default)]
    pub director_role_ids: Vec<String>,
    /// Who stands in for an absent referent.
    pub backup_user_id: Option<String>,
    pub alert_channel_id: Option<String>,
    #[serde(default)]
    pub alert_user_ids: Vec<String>,
    #[serde(default)]
    pub alert_events: Vec<String>,
    #[serde(default)]
    pub break_glass_approval: bool,
    #[serde(default)]
    pub report_enabled: bool,
    #[serde(default = "a_week")]
    pub stale_critical_days: i64,
    #[serde(default = "yes")]
    pub crisis_protocol: bool,
    #[serde(default = "a_month")]
    pub follow_up_days: i64,
    #[serde(default)]
    pub sanction_signal: bool,
    #[serde(default)]
    pub distress_watch: bool,
    #[serde(default)]
    pub network_pool: bool,
    #[serde(default = "a_year")]
    pub profile_retention_months: i64,
    pub access_reviewed_at: Option<DateTime<Utc>>,
}

fn yes() -> bool {
    true
}

/// In days.
fn a_week() -> i64 {
    7
}

/// In days.
fn a_month() -> i64 {
    30
}

/// In months.
fn a_year() -> i64 {
    12
}

/// `/wellbeing/alert-preview`: the message of each alert, by its code.
#[derive(Deserialize)]
pub struct AlertPreviews {
    pub previews: HashMap<String, String>,
}
