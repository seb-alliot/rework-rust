//! What the staff knows of one of its members: their grade and what may be done
//! to them, their figures, their clearances, their discipline and their path.
use std::cmp::Reverse;

use runique::prelude::*;

use super::{
    activity::{signed_percent, trend_of},
    clearances::{Clearances, Level},
    person::{People, Person, messages},
};
use crate::staff_management::{
    answer::{Member, Metric},
    dates::{from_now, precisely, spoken, tenure},
    discipline::warnings::Warning,
};
use guild_staff::team::member_sheet;
use pages_core::dashboard::shared::{
    answers::route_answers::{path_with, read_answer},
    page::member_visit::Visit,
    writing::translated_texts::{day, decimal, number, text, text_with},
};

/// In percent: a week that far under the month is a worry.
const WORRYING_DROP: i64 = -50;

/// `/staff/members/{id}`.
#[derive(Deserialize)]
struct Answer {
    stats: Stats,
}

/// Over their last thirty days of activity.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Stats {
    total_messages: i64,
    total_voice_minutes: i64,
}

/// As `components/staff/member_file.html` takes it.
#[derive(Serialize)]
pub struct MemberFile {
    person: Person,
    grade_since: String,
    facts: Vec<Fact>,
    /// Where their poles are changed, for who may.
    edit_poles: Option<String>,
    /// `None` when the server has no level, or the bot doesn't answer.
    clearances: Option<Clearances>,
    path_note: String,
    path: Vec<Step>,
    threshold: String,
    warnings: Vec<InForce>,
    warns: bool,
    /// Their file as a member of the server, for who sees the members.
    whole_file: Option<String>,
    closes_to: String,
}

#[derive(Serialize)]
struct Fact {
    label: String,
    value: String,
    note: String,
    is_warning: bool,
}

/// What happened to them in the staff.
#[derive(Serialize)]
struct Step {
    icon: &'static str,
    tone: &'static str,
    title: String,
    detail: String,
    ago: String,
    date: String,
}

#[derive(Serialize)]
struct InForce {
    reason: String,
    expires: Option<String>,
}

impl MemberFile {
    pub async fn load(visit: &Visit, people: &People<'_>, member: &Member) -> Self {
        let (answer, warnings, levels) = tokio::join!(
            read_answer::<Answer>(async {
                member_sheet::read(
                    visit.engine(),
                    visit.member.clone(),
                    path_with("user_id", &member.user_id)?,
                )
                .await
            }),
            Warning::ask_all(visit),
            Level::ask_all(visit),
        );
        let config = &people.staff.config;
        let may_edit = people.may_edit(member);
        let levels = levels.unwrap_or_default();
        let named = people.files.show(&member.user_id, None, None);
        Self {
            person: people.show(member),
            grade_since: member
                .current_role_started_at
                .map_or_else(String::new, |date| day(&date, people.zone)),
            facts: facts(
                member,
                people.metric(member),
                answer.map(|answer| answer.stats),
            ),
            edit_poles: may_edit.then(|| {
                let opened = [
                    ("member", member.user_id.as_str()),
                    ("poles", &member.user_id),
                ];
                people.view.address(&opened)
            }),
            clearances: (!levels.is_empty()).then(|| {
                let writes = people.staff.rights.is_admin;
                Clearances::of(member, people.organisation, &levels, writes)
            }),
            path_note: member.joined_staff_at.map_or_else(String::new, |date| {
                text_with("sx_tenure", &[("d", &tenure(&date))])
            }),
            path: path(member, people, warnings.unwrap_or_default()),
            threshold: format!(
                "{} {}",
                text_with(
                    "sx_threshold_sentence",
                    &[
                        ("demote", &config.warns_to_demote().to_string()),
                        ("blacklist", &config.warns_to_blacklist().to_string()),
                    ],
                ),
                text(if config.is_automatic() {
                    "sx_mode_auto_hint"
                } else {
                    "sx_mode_validation_hint"
                })
            ),
            warnings: member
                .warnings
                .iter()
                .map(|warning| InForce {
                    reason: warning.reason.clone(),
                    expires: warning.expires_at.map(|end| {
                        text_with("sx_expires", &[("when", &from_now(&end, people.zone))])
                    }),
                })
                .collect(),
            warns: people.may_warn(member),
            whole_file: named.file,
            closes_to: people.view.address(&[]),
        }
    }
}

impl MemberFile {
    /// Shown in their file as a member: it doesn't lead to itself.
    pub fn within_whole_file(self) -> Self {
        Self {
            whole_file: None,
            ..self
        }
    }
}

fn facts(member: &Member, metric: Option<&Metric>, stats: Option<Stats>) -> Vec<Fact> {
    let fact = |label: &str, value: String| Fact {
        label: text(label),
        value,
        note: String::new(),
        is_warning: false,
    };
    let none = || "-".to_string();
    let written = stats
        .as_ref()
        .map(|stats| stats.total_messages)
        .or_else(|| metric.map(|metric| messages(metric).round() as i64));
    let mut facts = vec![
        fact("sx_stat_messages", written.map_or_else(none, number)),
        fact(
            "sx_stat_voice",
            stats.map_or_else(none, |stats| spoken(stats.total_voice_minutes)),
        ),
    ];
    if let Some(metric) = metric {
        let trend = trend_of(metric.avg7d, metric.avg30d);
        facts.push(fact(
            "sm_col_progression_score",
            format!("{}/100", metric.progression_score),
        ));
        facts.push(Fact {
            note: text_with(
                "sx_vs_month",
                &[
                    ("avg", &decimal(metric.avg30d, 1)),
                    ("trend", &trend.map_or_else(none, signed_percent)),
                ],
            ),
            is_warning: trend.is_some_and(|trend| trend <= WORRYING_DROP),
            ..fact("sx_pace", decimal(metric.avg7d, 1))
        });
    }
    if let Some(date) = member.joined_staff_at {
        facts.push(fact("sx_col_tenure", tenure(&date)));
    }
    facts
}

/// The newest first.
fn path(member: &Member, people: &People, warnings: Vec<Warning>) -> Vec<Step> {
    let mut path: Vec<(DateTime<Utc>, Step)> = Vec::new();
    let mut add = |date: DateTime<Utc>, icon, tone, title: String, detail: String| {
        path.push((
            date,
            Step {
                icon,
                tone,
                title,
                detail,
                ago: from_now(&date, people.zone),
                date: precisely(&date, people.zone),
            },
        ));
    };
    for warning in warnings {
        if warning.staff_user_id != member.user_id {
            continue;
        }
        let (tone, title) = if warning.is_active {
            ("warning", "sx_tl_warning")
        } else {
            ("neutral", "sx_tl_warning_expired")
        };
        let detail = warning.by().map_or_else(
            || warning.reason.clone(),
            |by| format!("{} · {by}", warning.reason),
        );
        add(
            warning.created_at,
            "alert-triangle",
            tone,
            text(title),
            detail,
        );
    }
    if let Some(date) = member.suspended_at {
        let reason = member.suspended_reason.clone().unwrap_or_default();
        add(date, "pause", "danger", text("sx_tl_suspended"), reason);
    }
    for (held, shown) in member.hierarchy_grades.iter().zip(people.poles_of(member)) {
        if let Some(date) = held.joined_at {
            let pole = shown.pole.map_or_else(String::new, |pole| pole.name);
            let title = text_with("sx_tl_joined_hierarchy", &[("name", &pole)]);
            add(date, "git-branch", "neutral", title, held.grade.clone());
        }
    }
    if let Some(date) = member.current_role_started_at
        && member.current_role_started_at != member.joined_staff_at
    {
        let title = text_with("sx_tl_grade", &[("grade", &member.grade)]);
        add(date, "chevrons-up", "primary", title, String::new());
    }
    if let Some(date) = member.joined_staff_at {
        let title = text("sx_tl_joined");
        add(date, "user-plus", "primary", title, String::new());
    }
    path.sort_by_key(|(date, _)| Reverse(*date));
    path.into_iter().map(|(_, step)| step).collect()
}
