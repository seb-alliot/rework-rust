//! What is beside the planning: the tasks with no day yet, the absences to
//! decide, the member's day.
mod member_day;

use runique::chrono::TimeDelta;
use runique::prelude::*;

use super::{
    address::Address,
    answer::{Meeting, Task},
    clock::{Clock, short_day, short_weekday},
    details::priority,
    views::{Answer, Request},
};
use member_day::{COMPLETED, MyDay, countdown};
use tools::{figures::measures::PageTab, writing::translated_texts::text};

pub use member_day::Today;

#[derive(Serialize)]
pub struct Side<'a> {
    tabs: Vec<PageTab>,
    /// Where a task is added, and who has it; `None` outside the staff.
    adds: Option<Adds<'a>>,
    todos: Vec<Todo<'a>>,
    requests: Vec<Request<'a>>,
    /// Instead of the two others.
    day: Option<MyDay<'a>>,
}

#[derive(Serialize)]
struct Adds<'a> {
    sends: String,
    assignee: &'a str,
}

#[derive(Serialize)]
struct Todo<'a> {
    id: &'a str,
    /// Where its day is written.
    sends: String,
    title: &'a str,
    priority: String,
    href: String,
}

/// How far a meeting is asked about.
const INVITES_WITHIN: TimeDelta = TimeDelta::days(14);

/// The next meeting the member didn't answer yet.
#[derive(Serialize)]
pub struct Invite<'a> {
    id: &'a str,
    title: &'a str,
    when: String,
    href: String,
    starts_at: String,
    answer: Answer,
    /// Where the reminder of who answers later is written.
    reminds: String,
}

/// `18:00` today, `Mar. 22 déc. · 18:00` another day.
fn moment(at: &DateTime<Utc>, clock: &Clock) -> String {
    let (day, time) = (clock.date(at), clock.time(at));
    if day == clock.today() {
        time
    } else {
        format!("{} {} · {time}", short_weekday(day), short_day(day))
    }
}

impl<'a> Invite<'a> {
    pub fn among(
        meetings: impl Iterator<Item = &'a Meeting>,
        me: Option<&str>,
        address: &Address,
        clock: &Clock,
    ) -> Option<Self> {
        let (meeting, answer) = meetings
            .filter(|meeting| meeting.scheduled_at > clock.now)
            .filter(|meeting| meeting.scheduled_at <= clock.now + INVITES_WITHIN)
            .filter_map(|meeting| {
                let answer = Answer::to(meeting, me, address)?;
                (!answer.is_given()).then_some((meeting, answer))
            })
            .min_by_key(|(meeting, _)| meeting.scheduled_at)?;
        Some(Self {
            id: &meeting.id,
            title: &meeting.title,
            when: format!(
                "{} · {}",
                countdown(&meeting.scheduled_at, clock),
                moment(&meeting.scheduled_at, clock)
            ),
            href: address.opening(&format!("meeting:{}", meeting.id)),
            starts_at: meeting.scheduled_at.to_rfc3339(),
            answer,
            reminds: address.to("/reminders"),
        })
    }
}

impl<'a> Side<'a> {
    /// `me`: the member's record. `today`: when their day is what is shown.
    pub fn of(
        address: &Address,
        tasks: &'a [Task],
        requests: Vec<Request<'a>>,
        me: Option<&'a str>,
        today: Option<&Today<'a>>,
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
                assignee: me,
            }),
            todos: tasks
                .iter()
                .filter(|task| task.status != COMPLETED && task.due_date.is_none())
                .map(|task| Todo {
                    id: &task.id,
                    sends: address.to(&format!("/tasks/{}/move", task.id)),
                    title: &task.title,
                    priority: text(priority(&task.priority).0),
                    href: address.opening(&format!("task:{}", task.id)),
                })
                .collect(),
            requests,
            day: today.map(Today::shown),
        }
    }
}
