//! An absence or a task opened.
use std::ops::RangeInclusive;

use runique::prelude::*;

use super::{
    DEEDS, Details, Reader,
    badges::{Badge, priority},
};
use crate::{
    answer::{Absence, Person, Task},
    clock::{MINUTES_PER_DAY, length},
    views::Face,
};
use tools::{
    forms::form_choices::{Choice, SelectOption},
    writing::translated_texts::{text, text_with},
};

/// A button that moves it forward.
#[derive(Serialize)]
pub(super) struct Step {
    pub(super) label: String,
    pub(super) icon: &'static str,
    variant: &'static str,
    sends: String,
}

impl Step {
    pub(super) fn of(
        label: &str,
        icon: &'static str,
        variant: &'static str,
        sends: String,
    ) -> Self {
        Self {
            label: text(label),
            icon,
            variant,
            sends,
        }
    }
}

#[derive(Serialize)]
pub(super) struct Done {
    is_done: bool,
    label: String,
    sends: String,
}

/// With what makes it shorter and longer.
#[derive(Serialize)]
pub(super) struct Length {
    label: String,
    shorter: Step,
    longer: Step,
}

/// What its sheet changes one by one, each sent under its name to `sends`.
#[derive(Serialize)]
pub(super) struct TaskFields {
    sends: String,
    description: String,
    due: String,
    priorities: Vec<SelectOption>,
    assignee: String,
    people: Vec<Choice>,
}

/// How long a task may take, in minutes.
const LENGTHS: RangeInclusive<i64> = 15..=MINUTES_PER_DAY;

const USUAL_LENGTH: i64 = 60;

impl Reader<'_> {
    pub(super) fn absence(&self, absence: &Absence, details: Details) -> Details {
        let status = match absence.status.as_str() {
            "PENDING" => Badge::of("planning_absence_pending", "warning"),
            "ACKNOWLEDGED" => Badge::of("planning_absence_acknowledged", "primary"),
            "REJECTED" => Badge::of("planning_absence_rejected", "danger"),
            _ => Badge::of("planning_absence_approved", "success"),
        };
        let kind = absence.kind.as_deref().filter(|kind| !kind.is_empty());
        let kind = Badge {
            label: match kind {
                Some("Vacances") => text("planning_absence_type_holidays"),
                Some("Maladie") => text("planning_absence_type_sick"),
                Some("Examens") => text("planning_absence_type_exams"),
                None | Some("Autre") => text("planning_absence_type_default"),
                Some(own) => own.to_owned(),
            },
            tone: "neutral",
        };
        let address = self.address;
        let to = |status: &str| address.to(&format!("/absences/{}/status/{status}", absence.id));
        Details {
            title: absence.reason.clone(),
            badges: vec![kind, status],
            person: Some(Face::of(absence.staff_member.as_ref())),
            steps: if self.rights.decides(absence) {
                vec![
                    Step::of(
                        "planning_absence_approve",
                        "check",
                        "primary",
                        to("APPROVED"),
                    ),
                    Step::of("planning_absence_reject", "x", "danger", to("REJECTED")),
                ]
            } else {
                Vec::new()
            },
            removal: Some(self.removal("absences", &absence.id)),
            ..details
        }
    }

    pub(super) fn task(&self, task: &Task, details: Details) -> Details {
        let to = |path: &str| self.address.to(&format!("/tasks/{}/{path}", task.id));
        let (priority, tone) = priority(&task.priority);
        let (status, status_tone) = match task.status.as_str() {
            "COMPLETED" => ("planning_task_status_completed", "success"),
            "IN_PROGRESS" => ("planning_task_status_in_progress", "primary"),
            _ => ("planning_task_status_pending", "primary"),
        };
        let is_done = task.status == "COMPLETED";
        let done = Done {
            is_done,
            label: text(if is_done {
                "planning_task_mark_todo"
            } else {
                "planning_task_mark_done"
            }),
            sends: to(if is_done {
                "status/PENDING"
            } else {
                "status/COMPLETED"
            }),
        };
        let mut steps = Vec::new();
        let may_move = self.rights.settings || self.me == Some(task.assignee_id.as_str());
        if task.due_date.is_some() && may_move {
            steps.push(Step::of(
                "pln_m_back_to_todo",
                "inbox",
                "ghost",
                to("undated"),
            ));
        }
        Details {
            badges: vec![Badge::of(priority, tone), Badge::of(status, status_tone)],
            person: task
                .assignee
                .as_ref()
                .map(|assignee| Face::of(Some(assignee))),
            description: self.described(task.description.as_ref()),
            steps,
            done: Some(done),
            renames: Some(to("fields")),
            length: task.due_date.is_some().then(|| self.length(task)),
            fields: Some(self.task_fields(task, to("fields"))),
            reminders: Some(self.reminders(&task.reminders, "taskId", &task.id, None)),
            pins: self
                .lists
                .map(|lists| lists.pins_sent(&task.id, &to("pins"), DEEDS)),
            removal: Some(self.removal("tasks", &task.id)),
            ..details
        }
    }

    fn length(&self, task: &Task) -> Length {
        let minutes = task.duration_minutes.unwrap_or(USUAL_LENGTH);
        let step = length(self.step);
        let by = |label: &str, icon: &'static str, change: i64| {
            let changed = (minutes + change).clamp(*LENGTHS.start(), *LENGTHS.end());
            let path = format!("/tasks/{}/length/{changed}", task.id);
            Step {
                label: text_with(label, &[("step", &step)]),
                icon,
                variant: "ghost",
                sends: self.address.to(&path),
            }
        };
        Length {
            label: length(minutes),
            shorter: by("planning_shift_earlier", "minus", -self.step),
            longer: by("planning_shift_later", "plus", self.step),
        }
    }

    fn task_fields(&self, task: &Task, sends: String) -> TaskFields {
        let mut people: Vec<Choice> = self.staff.iter().copied().map(choice).collect();
        // Who left the staff still has it.
        let gone = task.assignee.as_ref().filter(|assignee| {
            let id = &assignee.id;
            !people.iter().any(|person| person.id == *id)
        });
        people.extend(gone.map(choice));
        let priorities = ["LOW", "MEDIUM", "HIGH"];
        TaskFields {
            sends,
            description: task.description.clone().unwrap_or_default(),
            due: task
                .due_date
                .map(|due| self.clock.field(&due))
                .unwrap_or_default(),
            priorities: priorities
                .into_iter()
                .map(|value| SelectOption::of(value, priority(value).0, value == task.priority))
                .collect(),
            assignee: task.assignee_id.clone(),
            people,
        }
    }
}

fn choice(person: &Person) -> Choice {
    Choice {
        id: person.id.clone(),
        name: person.name(),
    }
}
