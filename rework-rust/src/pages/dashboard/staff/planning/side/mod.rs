//! What is beside the planning: the tasks with no day yet, the absences to
//! decide, the member's day.
mod member_day;

use runique::prelude::*;

use super::{
    address::Address,
    answer::{Meeting, Task},
    clock::Clock,
    details::priority,
    views::{Answer, Request},
};
use member_day::{COMPLETED, MyDay, countdown};
use pages_core::dashboard::shared::{figures::measures::PageTab, writing::translated_texts::text};

pub use member_day::Today;

#[derive(Serialize)]
pub struct Side {
    tabs: Vec<PageTab>,
    /// Where a task is added, and who has it; `None` outside the staff.
    adds: Option<Adds>,
    todos: Vec<Todo>,
    requests: Vec<Request>,
    /// Instead of the two others.
    day: Option<MyDay>,
}

#[derive(Serialize)]
struct Adds {
    sends: String,
    assignee: String,
}

#[derive(Serialize)]
struct Todo {
    id: String,
    /// Where its day is written.
    sends: String,
    title: String,
    priority: String,
    href: String,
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
    /// Where the reminder of who answers later is written.
    reminds: String,
}

impl Invite {
    pub fn among<'a>(
        meetings: impl Iterator<Item = &'a Meeting>,
        me: Option<&str>,
        address: &Address,
        clock: &Clock,
    ) -> Option<Self> {
        let (meeting, answer) = meetings
            .filter(|meeting| meeting.scheduled_at > clock.now)
            .filter(|meeting| clock.date(&meeting.scheduled_at) == clock.today())
            .filter_map(|meeting| {
                let answer = Answer::to(meeting, me, address)?;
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
            reminds: address.to("/reminders"),
        })
    }
}

impl Side {
    /// `me`: the member's record. `today`: when their day is what is shown.
    pub fn of(
        address: &Address,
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
            adds: me.map(|me| Adds {
                sends: address.to("/tasks"),
                assignee: me.to_owned(),
            }),
            todos: tasks
                .iter()
                .filter(|task| task.status != COMPLETED && task.due_date.is_none())
                .map(|task| Todo {
                    id: task.id.clone(),
                    sends: address.to(&format!("/tasks/{}/move", task.id)),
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
