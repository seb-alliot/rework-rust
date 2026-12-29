//! What `/state` holds of the sanctions: the last 200, their reports, the
//! rules they can name, the scales and the settings.
use runique::chrono::{DateTime, Utc};
use runique::prelude::*;

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Saved {
    pub sanctions: Vec<Sanction>,
    pub sanction_reports: Vec<Report>,
    pub regulation_rules: Vec<Rule>,
    pub sanction_tables: Vec<Table>,
    pub moderator_role_id: String,
    pub sanction_alert_channel_id: String,
    pub propagate_sanctions: bool,
    pub sanction_report_enabled: Option<bool>,
    pub sanction_report_skip_bots: bool,
}

#[derive(Deserialize, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Sanction {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub status: String,
    /// Shared with the same sanction on their linked accounts: the id of the first one.
    #[serde(default)]
    pub group_id: Option<String>,
    pub target_user_id: String,
    #[serde(default)]
    pub target_tag: String,
    pub moderator_user_id: String,
    #[serde(default)]
    pub moderator_tag: String,
    #[serde(default)]
    pub reason: String,
    pub duration_seconds: Option<i64>,
    pub weight: Option<i64>,
    pub created_at: DateTime<Utc>,
    pub archived_at: Option<String>,
    pub archive_reason: Option<String>,
    #[serde(default = "appealable")]
    pub appealable: bool,
    pub appeal_lock_reason: Option<String>,
    /// The server of the network it was given on.
    pub origin_guild_id: Option<String>,
}

fn appealable() -> bool {
    true
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub id: String,
    pub sanction_id: Option<String>,
    pub incident_at: DateTime<Utc>,
    pub sanction_duration_label: Option<String>,
    #[serde(default)]
    pub broken_rules: String,
    #[serde(default)]
    pub detailed_reason: String,
    #[serde(default)]
    pub evidence_links: Vec<String>,
    pub additional_notes: Option<String>,
    pub created_by_user_id: String,
    pub created_by_tag: Option<String>,
}

impl Report {
    pub fn lacks_proof(&self) -> bool {
        self.evidence_links.is_empty()
    }
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Rule {
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub description: String,
    pub emoji: Option<String>,
    #[serde(default)]
    pub sort_order: i64,
    #[serde(default)]
    pub enabled: bool,
}

#[derive(Deserialize, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Table {
    #[serde(default)]
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub tiers: Vec<Tier>,
}

#[derive(Deserialize, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Tier {
    #[serde(default)]
    pub id: String,
    pub level: i64,
    pub action: String,
    pub duration_seconds: Option<i64>,
    #[serde(default = "default_one")]
    pub weight: i64,
    pub custom_reason: Option<String>,
}

fn default_one() -> i64 {
    1
}
