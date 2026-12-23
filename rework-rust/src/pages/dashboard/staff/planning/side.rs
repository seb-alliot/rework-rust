//! What is beside the planning: the tasks with no day yet, the absences to
//! decide, the member's day.
use runique::prelude::serde_json::json;
use runique::prelude::*;

use super::{
    address::Address,
    answer::{Absence, Meeting, Task},
    clock::{Clock, long_day, short_day},
    details::priority,
    items::Item,
    views::{Answer, Face, Request},
};
use crate::pages::dashboard::shared::{
    measures::PageTab,
    translated_texts::{text, text_with},
};

const COMPLETED: &str = "COMPLETED";
/// What the text copied to Discord lists of the tasks.
const MOST_IN_RECAP: usize = 5;
const MINUTES_PER_HOUR: i64 = 60;

#[derive(Serialize)]
pub struct Side {
    tabs: Vec<PageTab>,
    /// What a task added here already has, in JSON; `None` outside the staff.
    adds: Option<String>,
    todos: Vec<Todo>,
    requests: Vec<Request>,
    /// Instead of the two others.
    day: Option<MyDay>,
}

#[derive(Serialize)]
struct Todo {
    id: String,
    /// Where its day is written.
    writes: String,
    title: String,
    priority: String,
    href: String,
}

#[derive(Serialize)]
struct MyDay {
    title: String,
    next: Option<Next>,
    agenda: Vec<Appointment>,
    absents: Vec<Absent>,
    absents_title: String,
    tasks: Vec<TaskLine>,
    done: Vec<TaskLine>,
    done_title: String,
    recap: String,
}

#[derive(Serialize)]
struct Next {
    title: String,
    when: String,
    detail: String,
    href: String,
    layer: &'static str,
}

#[derive(Serialize)]
struct Appointment {
    start: String,
    end: String,
    title: String,
    kind: String,
    href: String,
    layer: &'static str,
    is_over: bool,
}

#[derive(Serialize)]
struct Absent {
    face: Face,
    kind: String,
    href: String,
}

#[derive(Serialize)]
struct TaskLine {
    title: String,
    href: String,
    is_done: bool,
    is_important: bool,
    due: Option<String>,
    is_late: bool,
    writes: String,
    /// What ticking it sends, in JSON.
    body: String,
    label: String,
}

/// A meeting of today the member didn't answer yet.
#[derive(Serialize)]
pub struct Invite {
    id: String,
    title: String,
    when: String,
    href: String,
    starts_at: String,
    answer: Answer,
    /// The reminder sent without its time, in JSON.
    reminder: String,
}

/// The day of the whole staff, whatever the planning shows.
pub struct Today<'a> {
    pub clock: Clock,
    pub address: &'a Address,
    pub api: &'a str,
    /// Meetings, calls and the server's own, by start.
    pub agenda: Vec<Item<'a>>,
    pub absents: Vec<&'a Absence>,
    pub tasks: &'a [Task],
}

impl Invite {
    pub fn among<'a>(
        meetings: impl Iterator<Item = &'a Meeting>,
        me: Option<&str>,
        api: &str,
        address: &Address,
        clock: &Clock,
    ) -> Option<Self> {
        let (meeting, answer) = meetings
            .filter(|meeting| meeting.scheduled_at > clock.now)
            .filter(|meeting| clock.date(&meeting.scheduled_at) == clock.today())
            .filter_map(|meeting| {
                let answer = Answer::to(meeting, me, api)?;
                (!answer.is_given()).then_some((meeting, answer))
            })
            .min_by_key(|(meeting, _)| meeting.scheduled_at)?;
        Some(Self {
            id: meeting.id.clone(),
            title: meeting.title.clone(),
            when: format!(
                "{} · {}",
                countdown(&meeting.scheduled_at, clock),
                clock.time(&meeting.scheduled_at)
            ),
            href: address.opening(&format!("meeting:{}", meeting.id)),
            starts_at: meeting.scheduled_at.to_rfc3339(),
            answer,
            reminder:
                json!({ "message": meeting.title, "channelId": null, "meetingId": meeting.id })
                    .to_string(),
        })
    }
}

/// `dans 25 min`
fn countdown(at: &DateTime<Utc>, clock: &Clock) -> String {
    let minutes = (*at - clock.now).num_minutes();
    if minutes <= 0 {
        return text("planning_next_now");
    }
    let delay = if minutes < MINUTES_PER_HOUR {
        format!("{minutes} min")
    } else {
        format!("{} h", (minutes + MINUTES_PER_HOUR / 2) / MINUTES_PER_HOUR)
    };
    text_with("planning_next_in", &[("delay", &delay)])
}

impl Side {
    /// `me`: the member's record. `today`: when their day is what is shown.
    pub fn of(
        address: &Address,
        api: &str,
        tasks: &[Task],
        requests: Vec<Request>,
        me: Option<&str>,
        today: Option<&Today>,
    ) -> Self {
        let tab = |label: &str, side: &str, active: bool| PageTab {
            label: text(label),
            icon: "",
            href: address.with(&[("side", side)]),
            active,
        };
        Self {
            tabs: vec![
                tab("planning_side_todo", "", today.is_none()),
                tab("planning_my_day", "day", today.is_some()),
            ],
            adds: me.map(|me| {
                json!({ "priority": "MEDIUM", "dueDate": null, "assigneeId": me }).to_string()
            }),
            todos: tasks
                .iter()
                .filter(|task| task.status != COMPLETED && task.due_date.is_none())
                .map(|task| Todo {
                    id: task.id.clone(),
                    writes: format!("PATCH {api}/tasks/{}", task.id),
                    title: task.title.clone(),
                    priority: text(priority(&task.priority).0),
                    href: address.opening(&format!("task:{}", task.id)),
                })
                .collect(),
            requests,
            day: today.map(Today::shown),
        }
    }
}

impl Today<'_> {
    fn shown(&self) -> MyDay {
        let (clock, address) = (&self.clock, self.address);
        let next = self.agenda.iter().find(|item| item.end > clock.now);
        let lines = |is_done: bool| -> Vec<TaskLine> {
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
                    kind: absence.kind.clone().unwrap_or_default(),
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

    fn line(&self, task: &Task) -> TaskLine {
        let is_done = task.status == COMPLETED;
        let is_late = !is_done && task.due_date.is_some_and(|due| due < self.clock.now);
        let (to, label) = if is_done {
            ("PENDING", "planning_task_mark_todo")
        } else {
            (COMPLETED, "planning_task_mark_done")
        };
        TaskLine {
            title: task.title.clone(),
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
            writes: format!("PATCH {}/tasks/{}", self.api, task.id),
            body: json!({ "status": to }).to_string(),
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
