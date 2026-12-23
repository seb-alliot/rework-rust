//! `/tutoring/{id}`: one tutoring, as `TutoringPeriodView.svelte`. On top,
//! where it is and what comes next; in the middle, the objectives, the missions
//! and the logbook; aside, the decision, the reports and the presence.
use chrono_tz::Tz;
use runique::prelude::serde_json::json;
use runique::prelude::*;

use super::{
    Badge, Card, Choice, PATH, Targets,
    answer::{Candidates, Detail, ObjectiveState, PeriodAnswer, ReportKind, Role, Status},
    day_of, mentor_text, status_badge,
};
use crate::guild::tutoring;
use crate::guild::tutoring::tutoring_sheet;
use crate::pages::dashboard::shared::route_answers::{path_with, read_answer};
use crate::pages::dashboard::shared::{
    member_visit::Visit,
    menu_items::MenuItem,
    page_links::link_to,
    translated_texts::{text, text_with},
};

#[derive(Serialize)]
pub struct PeriodView {
    /// `None` when the bot doesn't find it, or it isn't the member's.
    shown: Option<Shown>,
}

#[derive(Serialize)]
struct Shown {
    id: String,
    title: String,
    description: String,
    head: Card,
    status: Badge,
    mentor: String,
    /// Coaches it while it goes on: reports, objectives, missions, decision.
    coaches: bool,
    is_ongoing: bool,
    /// The options of who manages it.
    menu: Vec<MenuItem>,
    objectives: Vec<Step>,
    /// Who manages may build the path when it is empty.
    programs: Option<String>,
    missions: Missions,
    logbook: Logbook,
    readiness: Vec<Ready>,
    conclusion: Option<String>,
    reports_every: String,
    reports: Vec<ReportRow>,
    voice: Option<String>,
    absences: Vec<AbsenceRow>,
    objective_states: Vec<Choice>,
    report_kinds: Vec<Choice>,
    statuses: Vec<Choice>,
    /// An administrator may close it before the minimum duration.
    may_force: bool,
    edit: Option<EditForm>,
    /// The home, once deleted.
    back: String,
}

#[derive(Serialize)]
struct Step {
    title: String,
    items: Vec<ObjectiveRow>,
}

#[derive(Serialize)]
struct ObjectiveRow {
    id: String,
    title: String,
    description: Option<String>,
    state: &'static str,
    label: String,
    tone: &'static str,
    is_acquired: bool,
}

#[derive(Serialize)]
struct Missions {
    list: Option<MissionList>,
    /// Who coaches may make the list.
    may_create: bool,
}

#[derive(Serialize)]
struct MissionList {
    id: String,
    open: String,
    open_label: String,
    items: Vec<MissionRow>,
    /// Who the missions are given to.
    assignee_body: String,
}

#[derive(Serialize)]
struct MissionRow {
    href: String,
    key: String,
    title: String,
    column: String,
    done: bool,
}

#[derive(Serialize)]
struct Logbook {
    hint: String,
    may_write: bool,
    entries: Vec<Entry>,
}

#[derive(Serialize)]
struct Entry {
    day: String,
    content: String,
}

#[derive(Serialize)]
struct Ready {
    icon: &'static str,
    tone: &'static str,
    label: String,
}

#[derive(Serialize)]
struct ReportRow {
    badge: Badge,
    by: String,
    content: String,
}

#[derive(Serialize)]
struct AbsenceRow {
    dates: String,
    reason: String,
}

#[derive(Serialize)]
struct EditForm {
    mentors: Vec<Choice>,
    mentor: String,
    targets: Targets,
    hierarchy: String,
    grade: String,
    duration: i64,
}

pub async fn load(visit: &Visit, id: &str, zone: &Tz) -> Option<PeriodView> {
    let is_id = !id.is_empty()
        && id
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '_' | '-'));
    if !is_id {
        return Some(PeriodView { shown: None });
    }
    let answer = read_answer::<PeriodAnswer>(async {
        tutoring_sheet::read(
            visit.engine(),
            visit.member.clone(),
            path_with("period_id", id)?,
        )
        .await
    })
    .await;
    let Some(PeriodAnswer { period, role }) = answer else {
        return Some(PeriodView { shown: None });
    };
    let candidates = if role == Role::Manager {
        read_answer::<Candidates>(tutoring::candidates::read(
            visit.engine(),
            visit.member.clone(),
        ))
        .await
    } else {
        None
    };
    Some(PeriodView {
        shown: Some(shown(visit, period, role, candidates, zone)),
    })
}

fn shown(
    visit: &Visit,
    period: Detail,
    role: Role,
    candidates: Option<Candidates>,
    zone: &Tz,
) -> Shown {
    let guild = visit.guild_id();
    let summary = &period.summary;
    let is_manager = role == Role::Manager;
    let is_ongoing = summary.status == Status::Ongoing;
    let coaches = matches!(role, Role::Manager | Role::Mentor) && is_ongoing;
    let name = summary.apprentice.name();
    let api = format!(
        "/api/dashboard/guilds/{guild}/tutoring/periods/{}",
        summary.id
    );
    let back = link_to(guild, PATH);
    let menu = if is_manager {
        vec![
            MenuItem {
                label: text("tu_edit"),
                icon: "pencil",
                opens: "tu-edit",
                ..MenuItem::default()
            },
            MenuItem {
                label: text("common_delete"),
                icon: "trash",
                writes: format!("DELETE {api}"),
                confirms: format!(
                    "{}\n\n{}",
                    text_with("tu_delete_title", &[("name", &name)]),
                    text("tu_delete_desc")
                ),
                goes_to: back.clone(),
                ..MenuItem::default()
            },
        ]
    } else {
        Vec::new()
    };
    let mut objectives: Vec<(String, Vec<ObjectiveRow>)> = Vec::new();
    for objective in &period.objectives {
        let (state, label, tone) = match objective.state {
            ObjectiveState::Unchecked => ("UNCHECKED", "tu_obj_todo", "neutral"),
            ObjectiveState::Known => ("KNOWN", "tu_obj_seen", "primary"),
            ObjectiveState::Acquired => ("ACQUIRED", "tu_obj_acquired", "success"),
        };
        let row = ObjectiveRow {
            id: objective.id.clone(),
            title: objective.title.clone(),
            description: objective
                .description
                .clone()
                .filter(|text| !text.is_empty()),
            state,
            label: text(label),
            tone,
            is_acquired: objective.state == ObjectiveState::Acquired,
        };
        match objectives
            .iter_mut()
            .find(|(step, _)| *step == objective.category)
        {
            Some((_, rows)) => rows.push(row),
            None => objectives.push((objective.category.clone(), vec![row])),
        }
    }
    let objectives = objectives
        .into_iter()
        .map(|(step, items)| {
            let done = items.iter().filter(|item| item.is_acquired).count();
            Step {
                title: format!("{step} · {done}/{}", items.len()),
                items,
            }
        })
        .collect();
    let missions = Missions {
        list: period.missions.as_ref().map(|missions| {
            let list = &missions.list;
            MissionList {
                id: list.id.clone(),
                open: link_to(guild, &format!("/doing-lists/{}", list.id)),
                open_label: text_with("tu_missions_open", &[("key", &list.key)]),
                items: missions
                    .items
                    .iter()
                    .map(|mission| MissionRow {
                        href: link_to(
                            guild,
                            &format!("/doing-lists/{}?card={}", list.id, mission.id),
                        ),
                        key: mission.key.clone(),
                        title: mission.title.clone(),
                        column: mission.column.clone(),
                        done: mission.done,
                    })
                    .collect(),
                assignee_body: json!({ "assigneeId": summary.apprentice.id }).to_string(),
            }
        }),
        may_create: matches!(role, Role::Manager | Role::Mentor),
    };
    let logbook = Logbook {
        hint: text(if role == Role::Apprentice {
            "tu_logbook_hint_self"
        } else {
            "tu_logbook_hint_other"
        }),
        may_write: matches!(role, Role::Apprentice | Role::Manager) && is_ongoing,
        entries: period
            .logs
            .iter()
            .map(|log| Entry {
                day: day_of(&log.date, zone),
                content: log.content.clone(),
            })
            .collect(),
    };
    let readiness = period
        .readiness
        .iter()
        .map(|check| {
            let (value, target) = (check.value.to_string(), check.target.to_string());
            let values = [("value", value.as_str()), ("target", target.as_str())];
            let label = match check.key.as_str() {
                "duration" => text_with("tu_ready_duration", &values),
                "objectives" => text_with("tu_ready_objectives", &values),
                _ => text_with("tu_ready_reports", &values),
            };
            let (icon, tone) = if check.ok {
                ("check-circle", "ok")
            } else if check.blocking {
                ("x-circle", "bad")
            } else {
                ("alert-circle", "warn")
            };
            Ready { icon, tone, label }
        })
        .collect();
    let may_force = visit.member.access.can_manage_settings()
        && period
            .readiness
            .iter()
            .any(|check| check.key == "duration" && !check.ok);
    let reports = period
        .reports
        .iter()
        .map(|report| {
            let (label, tone) = match report.kind {
                ReportKind::Positive => ("tu_report_positive", "success"),
                ReportKind::Neutral => ("tu_report_neutral", "neutral"),
                ReportKind::Negative => ("tu_report_negative", "danger"),
            };
            ReportRow {
                badge: Badge {
                    label: text(label),
                    tone,
                },
                by: format!(
                    "{} · {}",
                    report.author.name(),
                    day_of(&report.created_at, zone)
                ),
                content: report.content.clone(),
            }
        })
        .collect();
    let voice = period.vocal_stats.as_ref().map(|stats| {
        text_with(
            "tu_presence_voice",
            &[
                (
                    "hours",
                    &((stats.voice_time_seconds as f64 / 3600.0).round() as i64).to_string(),
                ),
                ("sessions", &stats.voice_session_count.to_string()),
            ],
        )
    });
    let absences = period
        .absences
        .iter()
        .map(|absence| AbsenceRow {
            dates: format!(
                "{} → {}",
                day_of(&absence.start_date, zone),
                match absence.end_date.as_ref().filter(|_| !absence.is_indefinite) {
                    Some(end) => day_of(end, zone),
                    None => text("tu_presence_open_ended"),
                }
            ),
            reason: absence.reason.clone(),
        })
        .collect();
    let edit = candidates.map(|candidates| EditForm {
        mentors: std::iter::once(Choice::of("", text("tu_no_mentor_option")))
            .chain(
                candidates
                    .members
                    .iter()
                    .filter(|member| member.person.id != summary.apprentice.id)
                    .map(|member| {
                        let name = member.person.name();
                        let label = if member.is_tutor {
                            format!("{name} · {}", text("tu_tutor_tag"))
                        } else {
                            name
                        };
                        Choice::of(&member.person.id, label)
                    }),
            )
            .collect(),
        mentor: summary
            .mentor
            .as_ref()
            .map(|mentor| mentor.id.clone())
            .unwrap_or_default(),
        targets: Targets::of(&candidates),
        hierarchy: summary.hierarchy_id.clone().unwrap_or_default(),
        grade: summary.target_grade.clone().unwrap_or_default(),
        duration: summary.planned_duration_days,
    });
    Shown {
        id: summary.id.clone(),
        description: match summary
            .target_grade
            .as_deref()
            .filter(|grade| !grade.is_empty())
        {
            Some(grade) => text_with("tu_detail_desc_grade", &[("grade", grade)]),
            None => text("tu_detail_desc"),
        },
        head: Card::of(visit, summary, zone, false),
        status: status_badge(summary.status),
        mentor: mentor_text(summary.mentor.as_ref()),
        coaches,
        is_ongoing,
        menu,
        objectives,
        programs: is_manager.then(|| link_to(guild, &format!("{PATH}/programs"))),
        missions,
        logbook,
        readiness,
        conclusion: (!is_ongoing).then(|| summary.notes.clone().unwrap_or_default()),
        reports_every: text_with(
            "tu_reports_every",
            &[("days", &period.config.report_interval_days.to_string())],
        ),
        reports,
        voice,
        absences,
        objective_states: vec![
            Choice::of("UNCHECKED", text("tu_obj_todo")),
            Choice::of("KNOWN", text("tu_obj_seen")),
            Choice::of("ACQUIRED", text("tu_obj_acquired")),
        ],
        report_kinds: vec![
            Choice::of("POSITIVE", text("tu_report_positive")),
            Choice::of("NEUTRAL", text("tu_report_neutral")),
            Choice::of("NEGATIVE", text("tu_report_negative")),
        ],
        statuses: vec![
            Choice::of("PASSED", text("tu_decision_pass")),
            Choice::of("FAILED", text("tu_decision_fail")),
        ],
        may_force,
        edit,
        back,
        title: name,
    }
}
