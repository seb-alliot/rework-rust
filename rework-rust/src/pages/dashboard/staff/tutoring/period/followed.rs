//! What the tutoring followed: its objectives, its missions, its logbook, then
//! the reports and the presence, as the page shows them.
use std::borrow::Cow;

use runique::chrono_tz::Tz;

use super::page_parts::{
    AbsenceRow, EditForm, Entry, Logbook, MissionList, MissionRow, Missions, ObjectiveRow, Ready,
    ReportRow, Step,
};
use crate::{
    Badge, Choice, Targets,
    answer::{Candidates, Detail, ObjectiveState, ReportKind, Role, Summary},
    day_of,
};
use tools::{
    page::page_links::link_to,
    writing::translated_texts::{text, text_with},
};

/// The objectives, by step.
pub(super) fn objectives(period: &Detail) -> Vec<Step<'_>> {
    let mut objectives: Vec<(&str, Vec<ObjectiveRow>)> = Vec::new();
    for objective in &period.objectives {
        let (state, label, tone) = match objective.state {
            ObjectiveState::Unchecked => ("UNCHECKED", "tu_obj_todo", "neutral"),
            ObjectiveState::Known => ("KNOWN", "tu_obj_seen", "primary"),
            ObjectiveState::Acquired => ("ACQUIRED", "tu_obj_acquired", "success"),
        };
        let row = ObjectiveRow {
            id: &objective.id,
            title: &objective.title,
            description: objective
                .description
                .as_deref()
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
            None => objectives.push((&objective.category, vec![row])),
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

pub(super) fn missions<'a>(period: &'a Detail, role: Role, guild: &str) -> Missions<'a> {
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
                        key: &mission.key,
                        title: &mission.title,
                        column: &mission.column,
                        done: mission.done,
                    })
                    .collect(),
            }
        }),
        may_create: matches!(role, Role::Manager | Role::Mentor),
    }
}

pub(super) fn logbook<'a>(
    period: &'a Detail,
    role: Role,
    is_ongoing: bool,
    zone: &Tz,
) -> Logbook<'a> {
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
                content: &log.content,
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

pub(super) fn reports<'a>(period: &'a Detail, zone: &Tz) -> Vec<ReportRow<'a>> {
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
                content: &report.content,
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

pub(super) fn absences<'a>(period: &'a Detail, zone: &Tz) -> Vec<AbsenceRow<'a>> {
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
            reason: &absence.reason,
        })
        .collect()
}

pub(super) fn edit_form<'a>(candidates: &'a Candidates, summary: &'a Summary) -> EditForm<'a> {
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
                            Cow::Owned(format!("{name} · {}", text("tu_tutor_tag")))
                        } else {
                            Cow::Borrowed(name)
                        };
                        Choice::of(&member.person.id, label)
                    }),
            )
            .collect(),
        mentor: summary.mentor.as_ref().map_or("", |mentor| &mentor.id),
        targets: Targets::of(candidates),
        hierarchy: summary.hierarchy_id.as_deref().unwrap_or_default(),
        grade: summary.target_grade.as_deref().unwrap_or_default(),
        duration: summary.planned_duration_days,
    }
}
