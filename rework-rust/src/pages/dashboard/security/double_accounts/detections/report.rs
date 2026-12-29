//! The report of one of them, with the deep analysis.
use runique::chrono::{DateTime, Utc};
use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::{
    detection::{Alt, Detection, Evidence, Reason, risk_of},
    shown_list::{age_label, alts_of},
};
use dashboard_frame::{
    people::shown_members::{MemberFiles, ShownMember},
    visit::member_visit::Visit,
};
use guild_core::access::Own;
use guild_members::double_accounts::{MemberInPath, evidence::suspects};
use tools::{
    answers::route_answers::read_long_answer,
    writing::translated_texts::{day, text, text_with},
};

/// `/detections/{id}`: the deep analysis of one suspect.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Deep {
    evidence: Option<Evidence>,
    #[serde(default)]
    suspected_alts: Vec<Alt>,
}

/// The report of a suspect, in a dialog opened by `?report=`.
#[derive(Serialize)]
pub struct Report {
    pub(super) id: String,
    member: ShownMember,
    handle: String,
    pub(super) score: Option<i64>,
    pub(super) risk: &'static str,
    summary: String,
    /// The list's evidence only: the deep analysis didn't answer.
    is_light: bool,
    pub(super) alts: Vec<ReportAlt>,
    pub(super) reasons: Vec<ReportReason>,
    created: String,
    joined: String,
    age: String,
    messages: i64,
    /// Where the dialog sends back once closed.
    closes_to: String,
}

#[derive(Serialize)]
pub(super) struct ReportAlt {
    member: ShownMember,
    pub(super) id: String,
}

#[derive(Serialize)]
pub(super) struct ReportReason {
    pub(super) label: String,
    detail: String,
    pub(super) score: i64,
    pub(super) kind: String,
}

impl Report {
    pub async fn ask(
        visit: &Visit,
        members: &MemberFiles<'_>,
        found: &[Detection],
        id: &str,
        closes_to: &str,
        zone: &Tz,
    ) -> Option<Self> {
        let listed = found.iter().find(|detection| detection.id == id)?;
        let mut detection = listed.clone();
        let user_id = id.to_string();
        let deep = read_long_answer::<Deep>(suspects::read_one(
            visit.engine(),
            Own(visit.member.clone()),
            Path(MemberInPath { user_id }),
        ))
        .await;
        let is_light = deep.is_none();
        if let Some(deep) = deep {
            detection.evidence = deep.evidence;
            detection.suspected_alts = deep.suspected_alts;
        }
        let mut reasons: Vec<&Reason> = detection
            .evidence
            .iter()
            .flat_map(|evidence| &evidence.reasons)
            .collect();
        reasons.sort_by_key(|reason| std::cmp::Reverse(reason.score));
        let summary = detection
            .evidence
            .as_ref()
            .map_or_else(String::new, |evidence| {
                let count = evidence.reasons.len();
                format!(
                    "{} - {}",
                    text(&format!("da_risk_{}", risk_of(evidence.total_score))),
                    text_with(
                        if count > 1 {
                            "da_signal_other"
                        } else {
                            "da_signal_one"
                        },
                        &[("count", &count.to_string())]
                    )
                )
            });
        Some(Self {
            member: members.show(
                &detection.id,
                Some(detection.name()),
                detection.avatar_url.as_deref(),
            ),
            handle: format!(
                "@{}",
                detection.username.as_deref().unwrap_or(&detection.id)
            ),
            score: detection
                .evidence
                .as_ref()
                .map(|evidence| evidence.total_score),
            risk: detection.risk(),
            summary,
            is_light,
            alts: detection
                .suspected_alts
                .iter()
                .zip(alts_of(&detection, members))
                .map(|(alt, member)| ReportAlt {
                    member,
                    id: alt.user_id.clone(),
                })
                .collect(),
            reasons: reasons
                .iter()
                .map(|reason| ReportReason {
                    label: detection.said(&reason.label),
                    detail: reason.detail.clone().unwrap_or_default(),
                    score: reason.score,
                    kind: reason.kind.replace('_', " "),
                })
                .collect(),
            created: relative(detection.account_created_at.as_ref(), zone),
            joined: relative(detection.guild_joined_at.as_ref(), zone),
            age: age_label(detection.account_age_ms),
            messages: detection.message_count,
            closes_to: closes_to.to_string(),
            id: detection.id,
        })
    }
}

/// `5 min ago`, `3 h ago`, `12 days ago`, then the date.
fn relative(date: Option<&DateTime<Utc>>, zone: &Tz) -> String {
    let Some(date) = date else {
        return text("mcm_unknown_f");
    };
    let minutes = (Utc::now() - *date).num_minutes().max(1);
    let ago = |name: &str, count: i64| text_with(name, &[("n", &count.to_string())]);
    match minutes {
        ..60 => ago("iv_ago_min", minutes),
        60..1440 => ago("iv_ago_hours", minutes / 60),
        1440..43200 => ago("iv_ago_days", minutes / 1440),
        _ => day(date, zone),
    }
}
