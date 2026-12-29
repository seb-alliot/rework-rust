//! What a case holds besides its summary: who follows it and when the cell
//! looks at it again, the referent of the network, what was written with who
//! reported it, its history, its tasks and its documents.
mod follow_up;
mod network_referent;
mod tasks_and_documents;
mod timeline;

use runique::chrono_tz::Tz;
use runique::prelude::*;

use crate::{
    saved::{CaseItem, Customization, NetworkPool, ReporterMessage, Status, TeamMember},
    tabs::Tab,
};
use dashboard_frame::people::shown_members::{MemberFiles, ShownMember};
use follow_up::FollowUp;
use named_members::Identity;
use network_referent::{Referent, referent};
use tasks_and_documents::{Documents, MOST_DOCUMENTS, MOST_TASKS, Plan, Tasks, document, planned};
use timeline::{Timeline, entries};
use tools::writing::translated_texts::{date_and_time, text, text_with};

pub use follow_up::{Shortcut, review_shortcuts};

/// As `wb_case_content` of `components/wellbeing/case_content.html` takes it.
#[derive(Serialize)]
pub struct Content<'a> {
    follow_up: FollowUp<'a>,
    /// `None` out of a network, unless the case has a referent there already.
    referent: Option<Referent<'a>>,
    /// `None` when who reported it kept no code to write with the cell.
    thread: Option<Thread<'a>>,
    tabs: [Tab; 3],
    timeline: Timeline<'a>,
    tasks: Tasks<'a>,
    documents: Documents<'a>,
}

#[derive(Serialize)]
struct Thread<'a> {
    messages: Vec<Said<'a>>,
    /// What stands for the messages while the page is kept discreet.
    hidden: String,
}

#[derive(Serialize)]
struct Said<'a> {
    is_reporter: bool,
    by: String,
    content: &'a str,
}

/// What the page knows to show what a case holds.
pub struct Held<'a> {
    pub status: &'a Status,
    pub custom: &'a Customization,
    pub files: &'a MemberFiles<'a>,
    pub zone: &'a Tz,
    /// The cell has addresses to send to the member the case is about.
    pub has_resources: bool,
    pub viewer: &'a str,
    pub team: &'a [TeamMember],
    pub pool: Option<&'a NetworkPool>,
    /// The members the bot named among the ones the case mentions.
    pub named: &'a HashMap<String, Identity>,
}

impl<'a> Held<'a> {
    pub fn may_write(&self) -> bool {
        self.status.can_write_cases
    }

    pub fn show(&self, id: &str) -> ShownMember {
        let known = self.named.get(id);
        self.files.show(
            id,
            known.map(|member| member.display_name.as_str()),
            known.and_then(|member| member.avatar_url.as_deref()),
        )
    }

    /// The cell without the member the case is about, and without the viewer
    /// when `with_viewer` is false.
    fn team_for(&self, subject: Option<&str>, with_viewer: bool) -> Vec<&'a TeamMember> {
        self.team
            .iter()
            .filter(|member| Some(member.id.as_str()) != subject)
            .filter(|member| with_viewer || member.id != self.viewer)
            .collect()
    }
}

/// The members the content of a case names by their id.
pub fn mentioned(case: &CaseItem) -> impl Iterator<Item = &str> {
    let events = case.events.iter();
    let given = events
        .filter(|event| event.kind == "ASSIGNEE")
        .filter_map(|event| event.to_value.as_deref());
    case.header.assignee_id.as_deref().into_iter().chain(given)
}

impl<'a> Content<'a> {
    pub fn of(case: &'a CaseItem, held: &Held<'a>) -> Self {
        let subject = case.header.subject_user_id.as_deref();
        let tasks = case.tasks.iter();
        let done = tasks.filter(|task| task.done_at.is_some()).count();
        Self {
            follow_up: FollowUp {
                assignee: case.header.assignee_id.as_deref().map(|id| held.show(id)),
                candidates: held.team_for(subject, true),
                takes: (Some(held.viewer) != subject).then_some(held.viewer),
                review: case
                    .header
                    .review_at
                    .map(|date| date.format("%Y-%m-%d").to_string())
                    .unwrap_or_default(),
                shortcuts: review_shortcuts(held.zone),
            },
            referent: referent(case, held),
            thread: case.has_tracking_code.then(|| thread(case, held)),
            tabs: tabs(case, done),
            timeline: Timeline {
                entries: entries(case, held),
                colleagues: held.team_for(subject, false),
            },
            tasks: tasks_of(case, done, held),
            documents: Documents {
                hidden: text_with(
                    "wb_discreet_attachments_hidden",
                    &[("count", &case.attachments.len().to_string())],
                ),
                documents: case.attachments.iter().map(document).collect(),
                may_add: held.may_write() && case.attachments.len() < MOST_DOCUMENTS,
            },
        }
    }
}

fn thread<'a>(case: &'a CaseItem, held: &Held<'a>) -> Thread<'a> {
    let messages = &case.reporter_messages;
    Thread {
        hidden: text_with(
            "wb_thread_hidden",
            &[("count", &messages.len().to_string())],
        ),
        messages: messages
            .iter()
            .map(|message| shown_message(message, held.zone))
            .collect(),
    }
}

fn tabs(case: &CaseItem, done: usize) -> [Tab; 3] {
    let total = case.tasks.len();
    let documents = case.attachments.len();
    let tab = |id, label: &str, icon, count| Tab {
        id,
        label: text(label),
        icon,
        count,
    };
    [
        tab("timeline", "wb_detail_timeline", "clock", None),
        tab(
            "tasks",
            "wb_tasks_title",
            "check-square",
            (total > 0).then(|| format!("{done}/{total}")),
        ),
        tab(
            "documents",
            "wb_attachments_title",
            "paperclip",
            (documents > 0).then(|| documents.to_string()),
        ),
    ]
}

fn tasks_of<'a>(case: &'a CaseItem, done: usize, held: &Held<'a>) -> Tasks<'a> {
    let total = case.tasks.len();
    let plans = held.custom.task_plans.iter();
    Tasks {
        total,
        done,
        percent: (done * 100 + total / 2).checked_div(total).unwrap_or(0),
        progress: text_with(
            "wb_tasks_progress",
            &[("done", &done.to_string()), ("total", &total.to_string())],
        ),
        tasks: case
            .tasks
            .iter()
            .map(|task| planned(task, held.zone))
            .collect(),
        may_add: held.may_write() && total < MOST_TASKS,
        plans: plans
            .map(|plan| Plan {
                id: &plan.id,
                name: format!("{} ({})", plan.label, plan.tasks.len()),
            })
            .collect(),
    }
}

fn shown_message<'a>(message: &'a ReporterMessage, zone: &Tz) -> Said<'a> {
    let from = if message.from_reporter {
        text("wb_thread_from_reporter")
    } else {
        text("wb_thread_from_cell")
    };
    Said {
        is_reporter: message.from_reporter,
        by: format!("{from} · {}", date_and_time(&message.created_at, zone)),
        content: &message.content,
    }
}
