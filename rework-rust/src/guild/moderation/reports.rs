//! The reports the staff writes on sanctions.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};

use super::MAX;
use crate::{common::format::iso_date, entities::sanction_report};

/// The latest reports written by the staff.
pub async fn latest(db: &ADb, guild_id: &str) -> Result<Vec<Value>, DbErr> {
    let reports = search!(sanction_report::Entity => GuildId eq guild_id, desc CreatedAt)
        .limit(MAX)
        .all(db)
        .await?;
    Ok(reports
        .into_iter()
        .map(|entry| {
            json!({
                "id": entry.id,
                "sanctionId": entry.sanction_id,
                "staffPseudo": entry.staff_pseudo,
                "incidentAt": iso_date(&entry.incident_at),
                "memberPseudo": entry.member_pseudo,
                "memberReference": entry.member_reference,
                "sanctionType": entry.sanction_type,
                "sanctionDurationLabel": entry.sanction_duration_label,
                "brokenRules": entry.broken_rules,
                "detailedReason": entry.detailed_reason,
                "evidenceLinks": web_links(entry.evidence_links.as_deref().unwrap_or_default()),
                "additionalNotes": entry.additional_notes,
                "createdByUserId": entry.created_by_user_id,
                "createdByTag": entry.created_by_tag,
                "createdAt": iso_date(&entry.created_at),
            })
        })
        .collect())
}

/// The links of a report a browser may open: the page shows them as they are.
fn web_links(links: &[String]) -> Vec<&str> {
    let is_web = |link: &&str| {
        link.split_once("://").is_some_and(|(scheme, _)| {
            scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https")
        })
    };
    links
        .iter()
        .map(|link| link.trim())
        .filter(is_web)
        .collect()
}
