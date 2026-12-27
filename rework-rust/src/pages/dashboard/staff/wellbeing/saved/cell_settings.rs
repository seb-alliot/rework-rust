//! The settings of the cell and the words it chose for itself.
use runique::prelude::*;

use super::Named;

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

/// The words of a cell that wrote none.
static NO_WORDS: Customization = Customization {
    categories: Vec::new(),
    tags: Vec::new(),
    crisis_tasks: Vec::new(),
    crisis_default: false,
    task_plans: Vec::new(),
    note_templates: Vec::new(),
};

impl Status {
    /// What the cell set for itself, empty for who doesn't read the cases.
    pub fn words(&self) -> &Customization {
        words_or_none(self.customization.as_ref())
    }
}

pub fn words_or_none(customization: Option<&Customization>) -> &Customization {
    customization.unwrap_or(&NO_WORDS)
}

/// A step of the cell's own: a case put there keeps its status.
#[derive(Deserialize)]
pub struct Stage {
    pub id: String,
    pub label: String,
}

/// What the cell set for itself, as the bot sends it.
#[derive(Deserialize)]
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
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Category {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub template: String,
    #[serde(default)]
    pub plan_id: Option<String>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CrisisTask {
    pub label: String,
    pub due_hours: i64,
}

#[derive(Deserialize, Serialize)]
pub struct NoteTemplate {
    #[serde(default)]
    pub id: String,
    pub label: String,
    pub text: String,
}

#[derive(Deserialize, Serialize)]
pub struct TaskPlan {
    pub id: String,
    pub label: String,
    pub tasks: Vec<PlanTask>,
}

/// `due_days`: how long after the plan is applied, if the task has a date.
#[derive(Deserialize, Serialize)]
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
    #[serde(default = "default_true")]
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
    #[serde(default = "default_true")]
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

fn default_true() -> bool {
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
