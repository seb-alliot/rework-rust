//! The members the bot suspects of a second account: the 200 it answers,
//! filtered and sorted here, and the report of one of them, with the deep
//! analysis the list leaves out.
use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use runique::prelude::*;

use super::Asked;
use crate::pages::dashboard::shared::{
    member_visit::Visit,
    shown_members::{MemberFiles, ShownMember},
    translated_texts::{day, text, text_with},
};

/// A suspect, as `/detections` lists it.
#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Detection {
    pub id: String,
    pub username: Option<String>,
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
    account_created_at: Option<DateTime<Utc>>,
    guild_joined_at: Option<DateTime<Utc>>,
    last_seen_at: Option<DateTime<Utc>>,
    #[serde(default)]
    message_count: i64,
    #[serde(default)]
    is_on_server: bool,
    account_age_ms: Option<i64>,
    #[serde(default)]
    pub suspected_alts: Vec<Alt>,
    pub evidence: Option<Evidence>,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Alt {
    pub user_id: String,
    pub username: Option<String>,
    pub avatar_url: Option<String>,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Evidence {
    #[serde(default)]
    pub reasons: Vec<Reason>,
    #[serde(default)]
    pub total_score: i64,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Reason {
    #[serde(rename = "type")]
    pub kind: String,
    pub label: String,
    pub score: i64,
    pub matched_user_id: Option<String>,
    pub detail: Option<String>,
}

impl Detection {
    pub fn score(&self) -> i64 {
        self.evidence
            .as_ref()
            .map_or(0, |evidence| evidence.total_score)
    }

    pub fn name(&self) -> &str {
        self.display_name
            .as_deref()
            .or(self.username.as_deref())
            .unwrap_or(&self.id)
    }

    fn risk(&self) -> &'static str {
        risk_of(self.score())
    }

    fn families(&self) -> Vec<&'static str> {
        let mut families: Vec<_> = self
            .evidence
            .iter()
            .flat_map(|evidence| &evidence.reasons)
            .filter_map(|reason| family_of(&reason.kind))
            .collect();
        families.sort_unstable();
        families.dedup();
        families
    }

    /// A reason's label, its mentions of an alt written with its name.
    fn said(&self, label: &str) -> String {
        let mut said = label.to_string();
        for alt in &self.suspected_alts {
            if let Some(name) = &alt.username {
                said = said.replace(&format!("<@{}>", alt.user_id), &format!("@{name}"));
            }
        }
        said
    }
}

/// `high` from 60, `medium` from 30.
pub fn risk_of(score: i64) -> &'static str {
    match score {
        60.. => "high",
        30.. => "medium",
        _ => "low",
    }
}

/// The families of signals, in the order the filter lists them.
const FAMILIES: [&str; 6] = [
    "arrival",
    "identity",
    "invites",
    "history",
    "behavior",
    "technical",
];

fn family_of(signal: &str) -> Option<&'static str> {
    Some(match signal {
        "young_account" | "creation_proximity" | "join_proximity" | "sequential_ids"
        | "repeat_rejoiner" | "no_profile_picture" => "arrival",
        "username_similarity" | "username_numeric_suffix" | "shared_avatar" | "shared_locale" => {
            "identity"
        }
        "invite_link" | "invite_loop" | "inviter_is_suspected_dc" | "same_inviter_multiple" => {
            "invites"
        }
        "banned_alt" | "shared_sanction_history" | "cross_server_alt" | "cross_server_link" => {
            "history"
        }
        "stylometry_match"
        | "ngram_match"
        | "activity_heatmap"
        | "temporal_exclusivity"
        | "cadence_match"
        | "daily_pattern"
        | "mention_network"
        | "never_interact"
        | "voice_alternation"
        | "low_activity_pair"
        | "role_pattern" => "behavior",
        "shared_ip" | "ip_subnet" | "device_fingerprint" | "oauth_connections" => "technical",
        _ => return None,
    })
}

/// The sorts, with the direction each starts in: the most worrying or the
/// latest first.
const SORTS: [(&str, &str, &str); 6] = [
    ("score", "da_sort_score", "desc"),
    ("accountAge", "da_sort_account_age", "asc"),
    ("joined", "da_sort_joined", "desc"),
    ("lastSeen", "da_sort_last_seen", "desc"),
    ("messages", "da_sort_messages", "desc"),
    ("name", "da_sort_name", "asc"),
];

/// The filters of the list, by address. All texts: the query is flattened.
#[derive(Deserialize, Default, Clone)]
pub struct Filters {
    q: Option<String>,
    presence: Option<String>,
    risk: Option<String>,
    signal: Option<String>,
    alts: Option<String>,
    sort: Option<String>,
    dir: Option<String>,
}

impl Filters {
    /// Their names in the address, and what they hold.
    pub fn pairs(&self) -> [(&'static str, &Option<String>); 7] {
        [
            ("q", &self.q),
            ("presence", &self.presence),
            ("risk", &self.risk),
            ("signal", &self.signal),
            ("alts", &self.alts),
            ("sort", &self.sort),
            ("dir", &self.dir),
        ]
    }
}

#[derive(Serialize)]
pub struct Detections {
    total: usize,
    present: usize,
    left: usize,
    query: String,
    presence: &'static str,
    presences: Vec<Choice>,
    risk: &'static str,
    risks: Vec<Choice>,
    signal: &'static str,
    signals: Vec<Choice>,
    alts_only: bool,
    sort: &'static str,
    sorts: Vec<Choice>,
    ascending: bool,
    /// The same list the other way round, and what its button says.
    other_dir: String,
    dir_label: String,
    count: String,
    filtered: bool,
    shown: Vec<Shown>,
}

/// As `components/actions/segmented.html` takes them, and the options of a select.
#[derive(Serialize)]
struct Choice {
    value: &'static str,
    label: String,
    icon: &'static str,
    title: &'static str,
}

#[derive(Serialize)]
struct Shown {
    id: String,
    member: ShownMember,
    /// `None` without evidence.
    score: Option<i64>,
    risk: &'static str,
    is_on_server: bool,
    handle: String,
    age: String,
    alts: Vec<ShownMember>,
    /// The first alt, linked by the button.
    first_alt: Option<String>,
    reasons: Vec<ShownReason>,
    more: String,
    report: String,
}

#[derive(Serialize)]
struct ShownReason {
    score: i64,
    label: String,
}

impl Detections {
    pub fn of(
        mut found: Vec<Detection>,
        asked: &Asked,
        members: &MemberFiles<'_>,
        here: &str,
    ) -> Self {
        let filters = &asked.filters;
        let pick = |asked: &Option<String>, values: &[&'static str]| {
            values
                .iter()
                .copied()
                .find(|value| asked.as_deref() == Some(*value))
                .unwrap_or("all")
        };
        let presence = pick(&filters.presence, &["present", "left"]);
        let risk = pick(&filters.risk, &["high", "medium", "low"]);
        let signal = pick(&filters.signal, &FAMILIES);
        let alts_only = filters.alts.is_some();
        let query = filters.q.clone().unwrap_or_default().trim().to_string();
        let (sort, _, usual) = SORTS
            .iter()
            .copied()
            .find(|(value, ..)| filters.sort.as_deref() == Some(*value))
            .unwrap_or(SORTS[0]);
        let ascending = match filters.dir.as_deref() {
            Some("asc") => true,
            Some("desc") => false,
            _ => usual == "asc",
        };
        let total = found.len();
        let present = found
            .iter()
            .filter(|detection| detection.is_on_server)
            .count();
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        for detection in &found {
            for family in detection.families() {
                *counts.entry(family).or_default() += 1;
            }
        }
        let needle = query.to_lowercase();
        found.retain(|d| {
            (presence != "present" || d.is_on_server)
                && (presence != "left" || !d.is_on_server)
                && (risk == "all" || d.risk() == risk)
                && (signal == "all" || d.families().contains(&signal))
                && (!alts_only || !d.suspected_alts.is_empty())
                && (needle.is_empty() || {
                    let mut haystack = vec![
                        d.display_name.clone(),
                        d.username.clone(),
                        Some(d.id.clone()),
                    ];
                    for alt in &d.suspected_alts {
                        haystack.push(alt.username.clone());
                        haystack.push(Some(alt.user_id.clone()));
                    }
                    haystack
                        .into_iter()
                        .flatten()
                        .collect::<Vec<_>>()
                        .join(" ")
                        .to_lowercase()
                        .contains(&needle)
                })
        });
        sort_by(&mut found, sort, ascending);
        let shown_count = found.len();
        // Open above the list as it is filtered.
        let report = asked.address(here);
        let report = format!(
            "{report}{}report=",
            if report.contains('?') { '&' } else { '?' }
        );
        let filtered =
            !query.is_empty() || presence != "all" || risk != "all" || signal != "all" || alts_only;
        Self {
            total,
            present,
            left: total - present,
            query,
            presence,
            presences: vec![
                choice("all", format!("{} ({total})", text("da_filter_all"))),
                choice("present", format!("{} ({present})", text("da_present"))),
                choice("left", format!("{} ({})", text("da_left"), total - present)),
            ],
            risk,
            risks: ["all", "high", "medium", "low"]
                .into_iter()
                .map(|value| choice(value, text(&format!("da_filter_risk_{value}"))))
                .collect(),
            signal,
            signals: std::iter::once(choice("all", text("da_filter_signal_all")))
                .chain(FAMILIES.iter().filter_map(|family| {
                    counts.get(family).map(|count| {
                        choice(
                            family,
                            format!("{} ({count})", text(&format!("da_signal_family_{family}"))),
                        )
                    })
                }))
                .collect(),
            alts_only,
            sort,
            sorts: SORTS
                .iter()
                .map(|(value, label, _)| choice(value, text(label)))
                .collect(),
            ascending,
            other_dir: {
                let dir = if ascending { "desc" } else { "asc" };
                let other = Asked {
                    filters: Filters {
                        dir: Some(dir.to_string()),
                        ..filters.clone()
                    },
                    ..Asked::default()
                };
                other.address(here)
            },
            dir_label: text(if ascending {
                "da_sort_asc"
            } else {
                "da_sort_desc"
            }),
            count: text_with(
                "da_detection_count",
                &[
                    ("shown", &shown_count.to_string()),
                    ("total", &total.to_string()),
                ],
            ),
            filtered,
            shown: found
                .iter()
                .map(|detection| shown(detection, members, &report))
                .collect(),
        }
    }
}

fn choice(value: &'static str, label: String) -> Choice {
    Choice {
        value,
        label,
        icon: "",
        title: "",
    }
}

/// An unknown value stays last, whichever the direction; equal ones go by score.
fn sort_by(found: &mut [Detection], sort: &str, ascending: bool) {
    let time = |date: &Option<DateTime<Utc>>| date.map(|date| date.timestamp_millis());
    found.sort_by(|a, b| {
        let order = match sort {
            "name" => Some(a.name().to_lowercase().cmp(&b.name().to_lowercase())),
            _ => {
                let value = |d: &Detection| match sort {
                    "accountAge" => d.account_age_ms,
                    "joined" => time(&d.guild_joined_at),
                    "lastSeen" => time(&d.last_seen_at),
                    "messages" => Some(d.message_count),
                    _ => Some(d.score()),
                };
                match (value(a), value(b)) {
                    (None, None) => Some(std::cmp::Ordering::Equal),
                    (None, _) => return std::cmp::Ordering::Greater,
                    (_, None) => return std::cmp::Ordering::Less,
                    (Some(a), Some(b)) => Some(a.cmp(&b)),
                }
            }
        };
        let order = order.unwrap_or(std::cmp::Ordering::Equal);
        let order = if ascending { order } else { order.reverse() };
        order.then_with(|| b.score().cmp(&a.score()))
    });
}

/// How old the account was on arrival, in the page's language: the bot writes
/// it in French only.
pub fn age_label(milliseconds: Option<i64>) -> String {
    let Some(milliseconds) = milliseconds else {
        return text("mcm_unknown_f");
    };
    let seconds = (milliseconds / 1000).max(1);
    let (days, hours, minutes) = (seconds / 86400, seconds % 86400 / 3600, seconds % 3600 / 60);
    let unit = |count: i64, name: &str| {
        text_with(
            &format!("da_age_{name}_{}", if count > 1 { "many" } else { "one" }),
            &[("count", &count.to_string())],
        )
    };
    let mut parts = Vec::new();
    if days > 0 {
        parts.push(unit(days, "day"));
    }
    if hours > 0 {
        parts.push(unit(hours, "hour"));
    }
    if minutes > 0 {
        parts.push(unit(minutes, "minute"));
    }
    if parts.is_empty() {
        parts.push(unit(seconds % 60, "second"));
    }
    parts.join(" ")
}

fn alts_of(detection: &Detection, members: &MemberFiles<'_>) -> Vec<ShownMember> {
    detection
        .suspected_alts
        .iter()
        .map(|alt| {
            let name = format!("@{}", alt.username.as_deref().unwrap_or(&alt.user_id));
            members.show(&alt.user_id, Some(&name), alt.avatar_url.as_deref())
        })
        .collect()
}

fn shown(d: &Detection, members: &MemberFiles<'_>, report: &str) -> Shown {
    let reasons = d
        .evidence
        .as_ref()
        .map_or(&[][..], |evidence| &evidence.reasons[..]);
    Shown {
        id: d.id.clone(),
        member: members.show(&d.id, Some(d.name()), d.avatar_url.as_deref()),
        score: d.evidence.as_ref().map(|evidence| evidence.total_score),
        risk: d.risk(),
        is_on_server: d.is_on_server,
        handle: format!(
            "@{} · {}",
            d.username.clone().unwrap_or_else(|| text("da_unknown")),
            d.id
        ),
        age: age_label(d.account_age_ms),
        alts: alts_of(d, members),
        first_alt: d.suspected_alts.first().map(|alt| alt.user_id.clone()),
        reasons: reasons
            .iter()
            .take(2)
            .map(|reason| ShownReason {
                score: reason.score,
                label: d.said(&reason.label),
            })
            .collect(),
        more: if reasons.len() > 2 {
            text_with(
                "da_more_signals",
                &[("count", &(reasons.len() - 2).to_string())],
            )
        } else {
            String::new()
        },
        report: format!("{report}{}", d.id),
    }
}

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
    id: String,
    member: ShownMember,
    handle: String,
    score: Option<i64>,
    risk: &'static str,
    summary: String,
    /// The list's evidence only: the deep analysis didn't answer.
    is_light: bool,
    alts: Vec<ReportAlt>,
    reasons: Vec<ReportReason>,
    created: String,
    joined: String,
    age: String,
    messages: i64,
    /// Where the dialog sends back once closed.
    closes_to: String,
}

#[derive(Serialize)]
struct ReportAlt {
    member: ShownMember,
    id: String,
}

#[derive(Serialize)]
struct ReportReason {
    label: String,
    detail: String,
    score: i64,
    kind: String,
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
        let deep = visit
            .ask_bot::<Deep>(&format!("/detections/{}", urlencoding::encode(id)))
            .await;
        let is_light = deep.is_none();
        if let Some(deep) = deep {
            detection.evidence = deep.evidence;
            detection.suspected_alts = deep.suspected_alts;
        }
        let mut reasons = detection
            .evidence
            .as_ref()
            .map(|evidence| evidence.reasons.clone())
            .unwrap_or_default();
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
