//! What the bot found in the server.
use runique::prelude::*;

/// `/raid-protection/audit`.
#[derive(Deserialize)]
pub(super) struct Answer {
    pub(super) report: Option<Report>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Report {
    pub(super) score: i64,
    pub(super) grade: String,
    pub(super) categories: Vec<CategoryScore>,
    pub(super) findings: Vec<Finding>,
    #[serde(default)]
    pub(super) degraded: Vec<String>,
    pub(super) stats: Stats,
    pub(super) generated_at: DateTime<Utc>,
    pub(super) duration_ms: i64,
}

#[derive(Deserialize)]
pub(super) struct CategoryScore {
    pub(super) category: String,
    pub(super) label: String,
    pub(super) score: i64,
    pub(super) counts: Counts,
}

#[derive(Deserialize)]
pub(super) struct Counts {
    pub(super) critical: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Stats {
    pub(super) member_count: i64,
    pub(super) admin_member_count: i64,
    pub(super) bot_count: i64,
    pub(super) webhook_count: Option<i64>,
}

#[derive(Deserialize)]
pub(super) struct Finding {
    pub(super) id: String,
    pub(super) category: String,
    pub(super) severity: String,
    pub(super) title: String,
    pub(super) detail: String,
    pub(super) recommendation: Option<String>,
    #[serde(default)]
    pub(super) weight: i64,
    #[serde(default)]
    pub(super) entities: Vec<Entity>,
    pub(super) fix: Option<Fix>,
    pub(super) link: Option<FindingLink>,
}

#[derive(Deserialize)]
pub(super) struct Entity {
    pub(super) id: String,
    pub(super) name: String,
    #[serde(rename = "type")]
    pub(super) kind: String,
    pub(super) detail: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct Fix {
    pub(super) label: String,
    #[serde(default)]
    pub(super) risky: bool,
}

#[derive(Deserialize)]
pub(super) struct FindingLink {
    pub(super) href: String,
    pub(super) label: String,
}
