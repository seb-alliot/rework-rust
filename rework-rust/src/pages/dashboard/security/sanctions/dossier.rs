//! The dossier of one sanction, opened by `?sanction=`: who and what in its
//! column, its report beside, read or written, as `SanctionDossier.svelte`,
//! `SanctionReportView.svelte` and the form of `Sanctions.svelte`.
use chrono::SecondsFormat;
use chrono_tz::Tz;
use reqwest::Url;
use runique::prelude::*;

use super::{
    labels::{duration_label, status_label, type_label},
    rules::{ShownRule, named},
    saved::{Report, Sanction},
};
use crate::pages::dashboard::shared::{
    form_choices,
    member_visit::Visit,
    shown_members::MemberFiles,
    translated_texts::{date_and_time, text, text_with},
};

/// Discord's own picture, for who has none.
const NO_AVATAR: &str = "https://cdn.discordapp.com/embed/avatars/0.png";

/// Who reads the dossier, and what they may do with it.
pub struct Reader<'a> {
    pub id: &'a str,
    pub may_moderate: bool,
    pub is_admin: bool,
    /// Writes the settings: opens a report without proof to complete it.
    pub may_configure: bool,
}

#[derive(Serialize)]
pub struct Dossier {
    id: String,
    title: String,
    subtitle: String,
    pictures: Vec<Picture>,
    facts: Vec<Fact>,
    /// The address without the dossier.
    closes_to: String,
    /// `view`, `create` or `edit`.
    mode: &'static str,
    report: Option<ShownReport>,
    form: Option<ReportForm>,
    /// The address of the report being written, while it is read.
    edits: Option<String>,
    /// The address of the report read, while it is written.
    cancels: String,
    may_create: bool,
    may_delete: bool,
    /// Where the sanctions page sends its report, which htmx then draws. `None`
    /// in the other pages.
    sends: Option<String>,
    /// Where it is deleted from.
    removes: String,
    /// What the delete asks, then the word to write.
    deletes: String,
    delete_word: String,
}

#[derive(Serialize)]
struct Picture {
    src: String,
    alt: String,
    href: Option<String>,
}

#[derive(Serialize)]
struct Fact {
    label: String,
    value: String,
    href: Option<String>,
    image_url: Option<String>,
}

#[derive(Serialize)]
struct ShownReport {
    incident: String,
    duration: String,
    proof_count: usize,
    reason: String,
    rules: Vec<ShownRule>,
    notes: Option<String>,
    evidence: Vec<Evidence>,
    author: String,
    author_file: Option<String>,
}

#[derive(Serialize)]
struct Evidence {
    link: String,
    /// `image`, `file`, `transcript` or `link`.
    kind: &'static str,
    icon: &'static str,
    kind_label: String,
    label: String,
}

/// The form of a report, filled with what it holds or with the sanction.
#[derive(Serialize)]
struct ReportForm {
    /// The report changed; empty for a new one.
    id: String,
    /// `POST …/sanctions/reports` or `PATCH …/sanctions/reports/{id}`.
    writes: String,
    is_new: bool,
    incident_at: String,
    duration: String,
    reason: String,
    notes: String,
    links: Vec<String>,
    rules: Vec<PickedRule>,
    /// The rules picked once, which the page no longer offers.
    gone_rules: Vec<ShownRule>,
    /// Why the report can't be written here, if so.
    reserved: Option<String>,
}

#[derive(Serialize)]
struct PickedRule {
    rule: ShownRule,
    picked: bool,
}

impl Dossier {
    #[allow(clippy::too_many_arguments)]
    pub async fn ask(
        visit: &Visit,
        members: &MemberFiles<'_>,
        sanction: &Sanction,
        report: Option<&Report>,
        offered: &[ShownRule],
        reader: &Reader<'_>,
        wants_edit: bool,
        closes_to: String,
        opened: String,
        api: &str,
        zone: &Tz,
    ) -> Self {
        let author = report.map(|report| report.created_by_user_id.as_str());
        let ids: Vec<&str> = [
            Some(sanction.target_user_id.as_str()),
            Some(sanction.moderator_user_id.as_str()),
            author,
        ]
        .into_iter()
        .flatten()
        .collect();
        let faces = form_choices::members(visit, &ids).await;
        let face = |id: &str| {
            faces
                .get(id)
                .and_then(|face| face.avatar_url.clone())
                .unwrap_or_else(|| NO_AVATAR.to_string())
        };
        let target = members.show(&sanction.target_user_id, Some(&sanction.target_tag), None);
        let moderator = members.show(
            &sanction.moderator_user_id,
            Some(&sanction.moderator_tag),
            None,
        );
        let mut facts = vec![
            Fact {
                label: text("sc_applied_to"),
                value: target.name.clone(),
                href: target.file.clone(),
                image_url: Some(face(&target.id)),
            },
            Fact {
                label: text("fiche_applied_by"),
                value: moderator.name.clone(),
                href: moderator.file.clone(),
                image_url: Some(face(&moderator.id)),
            },
            Fact {
                label: text("mcm_col_date"),
                value: date_and_time(&sanction.created_at, zone),
                href: None,
                image_url: None,
            },
            Fact {
                label: text("mcm_col_status"),
                value: status_label(&sanction.status),
                href: None,
                image_url: None,
            },
        ];
        if sanction
            .duration_seconds
            .is_some_and(|seconds| seconds != 0)
        {
            facts.push(Fact {
                label: text("mcm_duration"),
                value: duration_label(sanction.duration_seconds),
                href: None,
                image_url: None,
            });
        }
        if !sanction.reason.is_empty() {
            facts.push(Fact {
                label: text("mcm_col_reason"),
                value: sanction.reason.clone(),
                href: None,
                image_url: None,
            });
        }
        let pictures = [&target, &moderator]
            .into_iter()
            .map(|member| Picture {
                src: face(&member.id),
                alt: member.name.clone(),
                href: member.file.clone(),
            })
            .collect();
        let may_create = reader.may_moderate
            && report.is_none()
            && sanction.moderator_user_id == reader.id
            && !offered.is_empty();
        let may_edit = reader.may_moderate
            && report
                .is_some_and(|report| report.created_by_user_id == reader.id || reader.is_admin);
        // A report without proof opens on its form, for who issued the sanction
        // or writes the settings.
        let completes = report.is_some_and(Report::lacks_proof)
            && (sanction.moderator_user_id == reader.id || reader.may_configure);
        let mode = match report {
            None => "create",
            Some(_) if wants_edit && may_edit || completes => "edit",
            Some(_) => "view",
        };
        let form = match (mode, report) {
            ("create", _) => Some(ReportForm {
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
            }),
            ("edit", Some(report)) => {
                let kept = named(&report.broken_rules, offered);
                Some(ReportForm {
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
                })
            }
            _ => None,
        };
        let shown = report.filter(|_| mode == "view").map(|report| {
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
            ShownReport {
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
        });
        let kind = type_label(&sanction.kind, sanction.weight);
        Self {
            id: sanction.id.clone(),
            subtitle: if sanction.target_tag.is_empty() {
                text("sc_sanction_file")
            } else {
                format!("@{}", sanction.target_tag)
            },
            deletes: format!(
                "{} {} {} {}. {}",
                text("sc_delete_confirm_pre"),
                kind,
                text("sc_for_target"),
                sanction.target_tag,
                text("sc_irreversible"),
            ),
            delete_word: text("sc_delete_keyword"),
            title: kind,
            pictures,
            facts,
            edits: (mode == "view" && may_edit).then(|| format!("{opened}&edit=1")),
            cancels: opened,
            closes_to,
            mode,
            report: shown,
            form,
            may_create,
            may_delete: reader.is_admin,
            sends: None,
            removes: String::new(),
        }
    }

    /// Written from the sanctions page, at `page`: its forms go through htmx.
    pub fn sent_to(self, page: &str) -> Self {
        let sanction = urlencoding::encode(&self.id);
        let sends = self.form.as_ref().map(|form| {
            if form.is_new {
                format!("{page}/list/{sanction}/report")
            } else {
                format!("{page}/reports/{}", urlencoding::encode(&form.id))
            }
        });
        Self {
            removes: format!("{page}/list/{sanction}/remove"),
            sends,
            ..self
        }
    }

    /// Out of the sanctions page, a sanction isn't deleted.
    pub fn without_delete(self) -> Self {
        Self {
            may_delete: false,
            ..self
        }
    }
}

fn is_web(link: &str) -> bool {
    let lower = link.to_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://")
}

/// What a proof is, from its address: a preview rather than a link.
fn evidence_of(link: &str) -> Evidence {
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
