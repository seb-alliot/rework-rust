//! What the tutoring followed: its objectives, its missions, its logbook, then
//! the reports and the presence, as the page shows them.
use chrono_tz::Tz;

use super::page_parts::{
    AbsenceRow, EditForm, Entry, Logbook, MissionList, MissionRow, Missions, ObjectiveRow, Ready,
    ReportRow, Step,
};
use crate::{
    Badge, Choice, Targets,
    answer::{Candidates, Detail, ObjectiveState, ReportKind, Role, Summary},
    day_of,
};
use pages_core::dashboard::shared::{
    page::page_links::link_to,
    writing::translated_texts::{text, text_with},
};

/// The objectives, by step.
pub(super) fn objectives(period: &Detail) -> Vec<Step> {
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
    objectives
        .into_iter()
        .map(|(step, items)| {
            let done = items.iter().filter(|item| item.is_acquired).count();
            Step {
                title: format!("{step} · {done}/{}", items.len()),
                items,
            }
        })
        .collect()
}

pub(super) fn missions(period: &Detail, role: Role, guild: &str) -> Missions {
    Missions {
        list: period.missions.as_ref().map(|missions| {
            let list = &missions.list;
            MissionList {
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
            }
        }),
        may_create: matches!(role, Role::Manager | Role::Mentor),
    }
}

pub(super) fn logbook(period: &Detail, role: Role, is_ongoing: bool, zone: &Tz) -> Logbook {
    Logbook {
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
    }
}

/// What is still missing before the decision.
pub(super) fn readiness(period: &Detail) -> Vec<Ready> {
    period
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
        .collect()
}

pub(super) fn reports(period: &Detail, zone: &Tz) -> Vec<ReportRow> {
    period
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
        .collect()
}

pub(super) fn voice(period: &Detail) -> Option<String> {
    period.vocal_stats.as_ref().map(|stats| {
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
    })
}

pub(super) fn absences(period: &Detail, zone: &Tz) -> Vec<AbsenceRow> {
    period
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
        .collect()
}

pub(super) fn edit_form(candidates: Candidates, summary: &Summary) -> EditForm {
    EditForm {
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
    }
}
