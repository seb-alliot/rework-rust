//! The day of the member who reads the page.
use std::borrow::Cow;

use runique::prelude::*;

use crate::{
    address::Address,
    answer::{Absence, Task},
    clock::{Clock, MINUTES_PER_DAY, days_from_now, long_day, short_day},
    items::Item,
    views::Face,
};
use tools::writing::translated_texts::{text, text_with};

pub(super) const COMPLETED: &str = "COMPLETED";

/// What the text copied to Discord lists of the tasks.
const MOST_IN_RECAP: usize = 5;

const MINUTES_PER_HOUR: i64 = 60;

#[derive(Serialize)]
pub(super) struct MyDay<'a> {
    pub(super) title: String,
    next: Option<Next<'a>>,
    agenda: Vec<Appointment<'a>>,
    absents: Vec<Absent<'a>>,
    absents_title: String,
    tasks: Vec<TaskLine<'a>>,
    done: Vec<TaskLine<'a>>,
    done_title: String,
    recap: String,
}

#[derive(Serialize)]
struct Next<'a> {
    title: Cow<'a, str>,
    when: String,
    detail: String,
    href: String,
    layer: &'static str,
}

#[derive(Serialize)]
struct Appointment<'a> {
    start: String,
    end: String,
    title: Cow<'a, str>,
    kind: String,
    href: String,
    layer: &'static str,
    is_over: bool,
}

#[derive(Serialize)]
struct Absent<'a> {
    face: Face<'a>,
    kind: &'a str,
    href: String,
}

#[derive(Serialize)]
struct TaskLine<'a> {
    title: &'a str,
    href: String,
    is_done: bool,
    is_important: bool,
    due: Option<String>,
    is_late: bool,
    /// Where ticking it is written.
    sends: String,
    label: String,
}

/// The day of the whole staff, whatever the planning shows.
pub struct Today<'a> {
    pub clock: Clock,
    pub address: &'a Address<'a>,
    /// Meetings, calls and the server's own, by start.
    pub agenda: Vec<Item<'a>>,
    pub absents: Vec<&'a Absence>,
    pub tasks: &'a [Task],
}

/// `dans 25 min`
pub(super) fn countdown(at: &DateTime<Utc>, clock: &Clock) -> String {
    let minutes = (*at - clock.now).num_minutes();
    if minutes <= 0 {
        return text("planning_next_now");
    }
    if minutes >= MINUTES_PER_DAY {
        return days_from_now((clock.date(at) - clock.today()).num_days());
    }
    let delay = if minutes < MINUTES_PER_HOUR {
        format!("{minutes} min")
    } else {
        format!("{} h", (minutes + MINUTES_PER_HOUR / 2) / MINUTES_PER_HOUR)
    };
    text_with("planning_next_in", &[("delay", &delay)])
}

impl<'a> Today<'a> {
    pub(super) fn shown(&self) -> MyDay<'a> {
        let (clock, address) = (&self.clock, self.address);
        let next = self.agenda.iter().find(|item| item.end > clock.now);
        let lines = |is_done: bool| -> Vec<TaskLine<'a>> {
            self.tasks
                .iter()
                .filter(|task| (task.status == COMPLETED) == is_done)
                .map(|task| self.line(task))
                .collect()
        };
        let done = lines(true);
        MyDay {
            title: long_day(clock.today()),
            next: next.map(|item| Next {
                title: item.title.clone(),
                when: countdown(&item.start, clock),
                detail: format!("{} · {}", self.hours(item), text(item.layer.about().label)),
                href: address.opening(&item.key()),
                layer: item.layer.about().key,
            }),
            agenda: self
                .agenda
                .iter()
                .map(|item| Appointment {
                    start: clock.time(&item.start),
                    end: if item.layer.is_instant() {
                        String::new()
                    } else {
                        clock.time(&item.end)
                    },
                    title: item.title.clone(),
                    kind: text(item.layer.about().label),
                    href: address.opening(&item.key()),
                    layer: item.layer.about().key,
                    is_over: item.end < clock.now,
                })
                .collect(),
            absents: self
                .absents
                .iter()
                .map(|absence| Absent {
                    face: Face::of(absence.staff_member.as_ref()),
                    kind: absence.kind.as_deref().unwrap_or_default(),
                    href: address.opening(&format!("absence:{}", absence.id)),
                })
                .collect(),
            absents_title: format!("{} · {}", text("planning_absent_today"), self.absents.len()),
            tasks: lines(false),
            done_title: text_with("planning_tasks_done", &[("count", &done.len().to_string())]),
            done,
            recap: self.recap(),
        }
    }

    fn hours(&self, item: &Item) -> String {
        let start = self.clock.time(&item.start);
        if item.layer.is_instant() {
            start
        } else {
            format!("{start}–{}", self.clock.time(&item.end))
        }
    }

    fn line(&self, task: &'a Task) -> TaskLine<'a> {
        let is_done = task.status == COMPLETED;
        let is_late = !is_done && task.due_date.is_some_and(|due| due < self.clock.now);
        let (to, label) = if is_done {
            ("PENDING", "planning_task_mark_todo")
        } else {
            (COMPLETED, "planning_task_mark_done")
        };
        TaskLine {
            title: &task.title,
            href: self.address.opening(&format!("task:{}", task.id)),
            is_done,
            is_important: task.priority == "HIGH",
            due: task.due_date.as_ref().map(|due| {
                let day = short_day(self.clock.date(due));
                if is_late {
                    format!("{day} · {}", text("planning_task_overdue"))
                } else {
                    day
                }
            }),
            is_late,
            sends: self.address.to(&format!("/tasks/{}/status/{to}", task.id)),
            label: text(label),
        }
    }

    /// The day in a message for Discord, to copy.
    pub fn recap(&self) -> String {
        let day = long_day(self.clock.today());
        let mut lines = vec![
            format!(
                "**{}**",
                text_with("planning_recap_title", &[("day", &day)])
            ),
            String::new(),
        ];
        if self.agenda.is_empty() {
            lines.push(format!("• {}", text("planning_recap_no_event")));
        } else {
            lines.push(format!("**{}**", text("planning_recap_agenda")));
            lines.extend(self.agenda.iter().map(|item| {
                let kind = text(item.layer.about().label);
                format!("• `{}` {} ({kind})", self.hours(item), item.title)
            }));
        }
        let left: Vec<_> = self
            .tasks
            .iter()
            .filter(|task| task.status != COMPLETED)
            .collect();
        if !left.is_empty() {
            let count = left.len().to_string();
            let title = text_with("planning_recap_tasks", &[("count", &count)]);
            lines.extend([String::new(), format!("**{title}**")]);
            lines.extend(
                left.iter()
                    .take(MOST_IN_RECAP)
                    .map(|task| format!("• {}", task.title)),
            );
        }
        if !self.absents.is_empty() {
            let count = self.absents.len().to_string();
            let title = text_with("planning_recap_absents", &[("count", &count)]);
            let names: Vec<_> = self
                .absents
                .iter()
                .map(|absence| Face::of(absence.staff_member.as_ref()).name)
                .collect();
            lines.extend([String::new(), format!("**{title}** {}", names.join(", "))]);
        }
        lines.join("\n")
    }
}
