//! The reports the staff writes on sanctions.
use runique::prelude::Serialize;
use runique::{prelude::*, utils::aliases::ADb};

use crate::MAX;
use base_writing::format::iso_date;
use entities_sanctions::sanction_report;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedLatest {
    pub id: String,
    pub sanction_id: Option<String>,
    pub staff_pseudo: String,
    pub incident_at: String,
    pub member_pseudo: String,
    pub member_reference: String,
    pub sanction_type: entities_sanctions::sanction_report::SanctionType,
    pub sanction_duration_label: Option<String>,
    pub broken_rules: String,
    pub detailed_reason: String,
    pub evidence_links: Vec<String>,
    pub additional_notes: Option<String>,
    pub created_by_user_id: String,
    pub created_by_tag: Option<String>,
    pub created_at: String,
}

/// The latest reports written by the staff.
pub async fn latest(db: &ADb, guild_id: &str) -> Result<Vec<ListedLatest>, DbErr> {
    let reports = search!(sanction_report::Entity => GuildId eq guild_id, desc CreatedAt)
        .limit(MAX)
        .all(db)
        .await?;
    Ok(reports.into_iter().map(ListedLatest::from).collect())
}

impl From<sanction_report::Model> for ListedLatest {
    fn from(entry: sanction_report::Model) -> Self {
        Self {
            id: entry.id,
            sanction_id: entry.sanction_id,
            staff_pseudo: entry.staff_pseudo,
            incident_at: iso_date(&entry.incident_at),
            member_pseudo: entry.member_pseudo,
            member_reference: entry.member_reference,
            sanction_type: entry.sanction_type,
            sanction_duration_label: entry.sanction_duration_label,
            broken_rules: entry.broken_rules,
            detailed_reason: entry.detailed_reason,
            evidence_links: web_links(entry.evidence_links.as_deref().unwrap_or_default()),
            additional_notes: entry.additional_notes,
            created_by_user_id: entry.created_by_user_id,
            created_by_tag: entry.created_by_tag,
            created_at: iso_date(&entry.created_at),
        }
    }
}

/// The links of a report a browser may open: the page shows them as they are.
fn web_links(links: &[String]) -> Vec<String> {
    let is_web = |link: &&str| {
        link.split_once("://").is_some_and(|(scheme, _)| {
            scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https")
        })
    };
    links
        .iter()
        .map(|link| link.trim())
        .filter(is_web)
        .map(str::to_string)
        .collect()
}
