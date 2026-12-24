//! An absence or a task opened.
use runique::prelude::*;

use super::{
    DEEDS, Details, Reader,
    badges::{Badge, priority},
};
use crate::{
    answer::{Absence, Task},
    views::Face,
};
use pages_core::dashboard::shared::writing::translated_texts::text;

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
        let mut steps = vec![if task.status == "COMPLETED" {
            Step::of(
                "planning_task_mark_todo",
                "rotate-ccw",
                "secondary",
                to("status/PENDING"),
            )
        } else {
            Step::of(
                "planning_task_mark_done",
                "check",
                "secondary",
                to("status/COMPLETED"),
            )
        }];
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
            places: (task.due_date.is_none() && may_move).then(|| to("move")),
            reminders: Some(self.reminders(&task.reminders, "taskId", &task.id, None)),
            pins: self
                .lists
                .map(|lists| lists.pins_sent(&task.id, &to("pins"), DEEDS)),
            removal: Some(self.removal("tasks", &task.id)),
            ..details
        }
    }
}
