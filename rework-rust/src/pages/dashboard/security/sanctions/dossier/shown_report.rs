//! The report of the sanction, read or written.
use chrono::SecondsFormat;
use chrono_tz::Tz;
use runique::prelude::*;

use crate::{
    labels::duration_label,
    rules::{ShownRule, named},
    saved::{Report, Sanction},
};
use pages_core::dashboard::shared::{
    people::shown_members::MemberFiles,
    writing::translated_texts::{date_and_time, text, text_with},
};
use reqwest::Url;

#[derive(Serialize)]
pub(super) struct ShownReport {
    pub(super) incident: String,
    pub(super) duration: String,
    pub(super) proof_count: usize,
    pub(super) reason: String,
    pub(super) rules: Vec<ShownRule>,
    pub(super) notes: Option<String>,
    pub(super) evidence: Vec<Evidence>,
    pub(super) author: String,
    pub(super) author_file: Option<String>,
}

#[derive(Serialize)]
pub(super) struct Evidence {
    link: String,
    /// `image`, `file`, `transcript` or `link`.
    pub(super) kind: &'static str,
    icon: &'static str,
    kind_label: String,
    label: String,
}

/// The form of a report, filled with what it holds or with the sanction.
#[derive(Serialize)]
pub(super) struct ReportForm {
    /// The report changed; empty for a new one.
    pub(super) id: String,
    /// `POST …/sanctions/reports` or `PATCH …/sanctions/reports/{id}`.
    pub(super) writes: String,
    pub(super) is_new: bool,
    pub(super) incident_at: String,
    pub(super) duration: String,
    pub(super) reason: String,
    pub(super) notes: String,
    pub(super) links: Vec<String>,
    pub(super) rules: Vec<PickedRule>,
    /// The rules picked once, which the page no longer offers.
    pub(super) gone_rules: Vec<ShownRule>,
    /// Why the report can't be written here, if so.
    pub(super) reserved: Option<String>,
}

#[derive(Serialize)]
pub(super) struct PickedRule {
    pub(super) rule: ShownRule,
    pub(super) picked: bool,
}

pub(super) fn is_web(link: &str) -> bool {
    let lower = link.to_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://")
}

/// What a proof is, from its address: a preview rather than a link.
pub(super) fn evidence_of(link: &str) -> Evidence {
    let (kind, label) = match Url::parse(link) {
        Err(_) => ("link", link.to_string()),
        Ok(url) => {
            let path = url.path();
            let tail = path
                .split('/')
                .rfind(|part| !part.is_empty())
                .unwrap_or_default()
                .to_string();
            let lower = path.to_lowercase();
            if path.starts_with("/transcripts/") {
                ("transcript", tail)
            } else if path.starts_with("/sanction-evidence/") {
                ("file", tail)
            } else if [".png", ".jpg", ".jpeg", ".gif", ".webp", ".avif"]
                .iter()
                .any(|end| lower.ends_with(end))
            {
                ("image", tail)
            } else {
                (
                    "link",
                    format!(
                        "{}{}",
                        url.host_str().unwrap_or_default(),
                        if path == "/" { "" } else { path }
                    ),
                )
            }
        }
    };
    let (icon, kind_label) = match kind {
        "image" => ("image", "fiche_evidence_image"),
        "file" => ("file-text", "fiche_evidence_file"),
        "transcript" => ("message-square", "fiche_evidence_transcript"),
        _ => ("link", "fiche_evidence_link"),
    };
    Evidence {
        link: link.to_string(),
        kind,
        icon,
        kind_label: text(kind_label),
        label,
    }
}

impl ShownReport {
    pub(super) fn of(
        report: &Report,
        offered: &[ShownRule],
        members: &MemberFiles<'_>,
        zone: &Tz,
    ) -> Self {
        let evidence: Vec<Evidence> = report
            .evidence_links
            .iter()
            .filter(|link| is_web(link))
            .map(|link| evidence_of(link))
            .collect();
        let author = members.show(
            &report.created_by_user_id,
            report.created_by_tag.as_deref(),
            None,
        );
        Self {
            incident: date_and_time(&report.incident_at, zone),
            duration: report
                .sanction_duration_label
                .clone()
                .filter(|label| !label.is_empty())
                .unwrap_or_else(|| "–".to_string()),
            proof_count: evidence.len(),
            reason: report.detailed_reason.clone(),
            rules: named(&report.broken_rules, offered),
            notes: report
                .additional_notes
                .clone()
                .filter(|notes| !notes.is_empty()),
            evidence,
            author: author.name,
            author_file: author.file,
        }
    }
}

impl ReportForm {
    /// A new report, filled with what the sanction says.
    pub(super) fn blank(
        sanction: &Sanction,
        offered: &[ShownRule],
        api: &str,
        may_create: bool,
    ) -> Self {
        Self {
            id: String::new(),
            writes: format!("POST {api}/sanctions/reports"),
            is_new: true,
            incident_at: sanction
                .created_at
                .to_rfc3339_opts(SecondsFormat::Millis, true),
            duration: duration_label(sanction.duration_seconds),
            reason: sanction.reason.clone(),
            notes: if sanction.reason.is_empty() {
                String::new()
            } else {
                text_with("sc_initial_reason", &[("reason", &sanction.reason)])
            },
            links: vec![String::new()],
            rules: offered
                .iter()
                .map(|rule| PickedRule {
                    rule: rule.clone(),
                    picked: false,
                })
                .collect(),
            gone_rules: Vec::new(),
            reserved: (!may_create).then(|| text("sc_report_reserved_hint")),
        }
    }

    /// The report changed.
    pub(super) fn filled(report: &Report, offered: &[ShownRule], api: &str) -> Self {
        let kept = named(&report.broken_rules, offered);
        Self {
            id: report.id.clone(),
            writes: format!("PATCH {api}/sanctions/reports/{}", report.id),
            is_new: false,
            incident_at: report
                .incident_at
                .to_rfc3339_opts(SecondsFormat::Millis, true),
            duration: report.sanction_duration_label.clone().unwrap_or_default(),
            reason: report.detailed_reason.clone(),
            notes: report.additional_notes.clone().unwrap_or_default(),
            links: if report.evidence_links.is_empty() {
                vec![String::new()]
            } else {
                report.evidence_links.clone()
            },
            rules: offered
                .iter()
                .map(|rule| PickedRule {
                    rule: rule.clone(),
                    picked: kept.iter().any(|picked| picked.id == rule.id),
                })
                .collect(),
            gone_rules: kept
                .into_iter()
                .filter(|picked| !offered.iter().any(|rule| rule.id == picked.id))
                .collect(),
            reserved: None,
        }
    }
}
