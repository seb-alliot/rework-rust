//! The tab « Sanctions »: those of the server with their reports, and a view of
//! those given elsewhere by the same bot.
use std::cmp::Reverse;

use runique::prelude::*;

use super::{
    Asked, Case,
    said::{counting, day, lasting, look_of},
};
use crate::pages::dashboard::shared::route_answers::read_state;
use crate::pages::dashboard::{
    security::sanctions::{
        dossier::{Dossier, Reader},
        labels::type_label,
        rules,
        saved::Saved,
    },
    shared::{
        local_dates::{LocalDate, relative},
        translated_texts::{text, text_with},
    },
};

const ACTIVE: &str = "ACTIVE";

#[derive(Serialize)]
pub struct SanctionsTab {
    elsewhere: Option<Elsewhere>,
    sanctions: Vec<ShownSanction>,
    /// The report opened.
    dossier: Option<Dossier>,
}

#[derive(Serialize)]
struct Elsewhere {
    description: String,
    breakdown: Vec<Counted>,
    recent: Vec<Given>,
    more: Option<String>,
}

#[derive(Serialize)]
struct Counted {
    label: String,
    tone: &'static str,
}

#[derive(Serialize)]
struct Given {
    look: Look,
    lasting: Option<String>,
    reason: String,
    server: String,
    date: LocalDate,
}

#[derive(Serialize)]
struct Look {
    label: String,
    icon: &'static str,
    tone: &'static str,
    status: String,
    is_active: bool,
}

#[derive(Serialize)]
struct ShownSanction {
    look: Look,
    date: LocalDate,
    by: String,
    reason: String,
    /// Where its report opens.
    report: Option<String>,
}

impl Look {
    fn of(kind: &str, weight: Option<i64>, status: &str) -> Self {
        let (icon, tone) = look_of(kind);
        Self {
            label: type_label(kind, weight),
            icon,
            tone,
            status: match status {
                ACTIVE => text("mcm_status_active"),
                "RESOLVED" => text("mcm_status_resolved"),
                "EXPIRED" => text("mcm_status_expired"),
                other => other.to_string(),
            },
            is_active: status == ACTIVE,
        }
    }
}

impl SanctionsTab {
    pub async fn ask(case: &Case<'_>, asked: &Asked) -> Self {
        let here = case.tab("sanctions");
        let file = case.file;
        let report_of = |id: &str| {
            let mut reports = file.sanction_reports.iter();
            reports.find(|report| report.sanction_id.as_deref() == Some(id))
        };
        let mut sanctions: Vec<_> = file.sanctions.iter().collect();
        sanctions.sort_by_key(|sanction| Reverse(sanction.created_at));
        let opened = asked.sanction.as_deref().and_then(|wanted| {
            let sanction = sanctions.iter().find(|sanction| sanction.id == wanted)?;
            Some((*sanction, report_of(wanted)?))
        });
        let dossier = match opened {
            None => None,
            Some((sanction, report)) => {
                // The articles a report can name are those of the server.
                let saved = read_state::<Saved>(case.visit).await;
                let saved = saved.unwrap_or_default();
                let may_write = case.state.may_settle("sanctions", case.visit.member.access);
                // Whoever settles the sanctions writes any report from here.
                let reader = Reader {
                    id: "",
                    may_moderate: may_write,
                    is_admin: may_write,
                    may_configure: false,
                };
                let (offered, api) = (rules::offered(&saved.regulation_rules), case.api());
                let dossier = Dossier::ask(
                    case.visit,
                    case.files,
                    sanction,
                    Some(report),
                    &offered,
                    &reader,
                    asked.edit.is_some(),
                    here.clone(),
                    format!("{here}?sanction={}", urlencoding::encode(&sanction.id)),
                    &api,
                    case.zone,
                );
                // Its form is sent from this tab.
                Some(dossier.await.sent_to(&here).without_delete())
            }
        };
        Self {
            elsewhere: Elsewhere::of(case),
            sanctions: sanctions
                .iter()
                .map(|sanction| ShownSanction {
                    look: Look::of(&sanction.kind, sanction.weight, &sanction.status),
                    date: day(Some(&sanction.created_at), case.zone),
                    by: text_with(
                        "mcm_by_moderator",
                        &[("moderator", &sanction.moderator_tag)],
                    ),
                    reason: sanction.reason.clone(),
                    report: report_of(&sanction.id)
                        .map(|_| format!("{here}?sanction={}", urlencoding::encode(&sanction.id))),
                })
                .collect(),
            dossier,
        }
    }
}

impl Elsewhere {
    fn of(case: &Case<'_>) -> Option<Self> {
        let known = &case.file.cross_server_sanctions;
        if !known.enabled || known.total <= 0 {
            return None;
        }
        let mut breakdown: Vec<_> = known
            .breakdown
            .iter()
            .filter(|(_, count)| **count > 0)
            .collect();
        breakdown.sort_by_key(|(kind, count)| (Reverse(**count), kind.as_str()));
        let more = known.total - known.recent.len() as i64;
        Some(Self {
            description: format!(
                "{} {}",
                counting(
                    known.total,
                    "mcm_cross_server_count_one",
                    "mcm_cross_server_count_other",
                ),
                counting(
                    known.server_count,
                    "mcm_cross_server_on_one",
                    "mcm_cross_server_on_other",
                )
            ),
            breakdown: breakdown
                .into_iter()
                .map(|(kind, count)| Counted {
                    label: format!("{} {count}", type_label(kind, None)),
                    tone: look_of(kind).1,
                })
                .collect(),
            recent: known
                .recent
                .iter()
                .map(|given| Given {
                    look: Look::of(&given.kind, None, &given.status),
                    lasting: given
                        .duration_seconds
                        .filter(|seconds| *seconds != 0)
                        .map(lasting),
                    reason: given
                        .reason
                        .as_deref()
                        .unwrap_or_default()
                        .trim()
                        .to_string(),
                    server: given.guild_name.clone(),
                    date: relative(Some(&given.created_at), case.zone),
                })
                .collect(),
            more: (more > 0).then(|| {
                counting(
                    more,
                    "mcm_cross_server_more_one",
                    "mcm_cross_server_more_other",
                )
            }),
        })
    }
}
