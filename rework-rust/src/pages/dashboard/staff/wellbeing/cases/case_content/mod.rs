//! What a case holds besides its summary: who follows it and when the cell
//! looks at it again, the referent of the network, what was written with who
//! reported it, its history, its tasks and its documents.
mod follow_up;
mod network_referent;
mod tasks_and_documents;
mod timeline;

use chrono_tz::Tz;
use runique::prelude::*;

use crate::saved::{CaseItem, Customization, NetworkPool, ReporterMessage, TeamMember};
use crate::tabs::Tab;
use follow_up::{FollowUp, Member};
use network_referent::{Referent, referent};
use pages_core::dashboard::shared::{
    forms::form_choices::Identity,
    people::shown_members::{MemberFiles, ShownMember},
    writing::translated_texts::{date_and_time, text, text_with},
};
use tasks_and_documents::{Documents, MOST_DOCUMENTS, MOST_TASKS, Tasks, document, planned};
use timeline::{Timeline, entries};

pub use follow_up::{Shortcut, review_shortcuts};

/// As `wb_case_content` of `components/wellbeing/case_content.html` takes it.
#[derive(Serialize)]
pub struct Content {
    follow_up: FollowUp,
    /// `None` out of a network, unless the case has a referent there already.
    referent: Option<Referent>,
    /// `None` when who reported it kept no code to write with the cell.
    thread: Option<Thread>,
    tabs: [Tab; 3],
    timeline: Timeline,
    tasks: Tasks,
    documents: Documents,
}

#[derive(Serialize)]
struct Thread {
    messages: Vec<Said>,
    /// What stands for the messages while the page is kept discreet.
    hidden: String,
}

#[derive(Serialize)]
struct Said {
    is_reporter: bool,
    by: String,
    content: String,
}

/// What the page knows to show what a case holds.
pub struct Held<'a> {
    pub custom: &'a Customization,
    pub files: &'a MemberFiles<'a>,
    pub zone: &'a Tz,
    pub may_write: bool,
    pub viewer: &'a str,
    pub team: &'a [TeamMember],
    pub pool: Option<&'a NetworkPool>,
    /// The members the bot named among the ones the case mentions.
    pub named: &'a HashMap<String, Identity>,
}

impl Held<'_> {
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
    fn team_for(&self, subject: Option<&str>, with_viewer: bool) -> Vec<Member> {
        self.team
            .iter()
            .filter(|member| Some(member.id.as_str()) != subject)
            .filter(|member| with_viewer || member.id != self.viewer)
            .map(|member| Member {
                id: member.id.clone(),
                name: member.name.clone(),
            })
            .collect()
    }
}

/// The members the content of a case names by their id.
pub fn mentioned(case: &CaseItem) -> Vec<&str> {
    let given = case
        .events
        .iter()
        .filter(|event| event.kind == "ASSIGNEE")
        .filter_map(|event| event.to_value.as_deref());
    case.header
        .assignee_id
        .as_deref()
        .into_iter()
        .chain(given)
        .collect()
}

impl Content {
    pub fn of(case: &CaseItem, held: &Held<'_>) -> Self {
        let subject = case.header.subject_user_id.as_deref();
        let done = case
            .tasks
            .iter()
            .filter(|task| task.done_at.is_some())
            .count();
        let total = case.tasks.len();
        Self {
            follow_up: FollowUp {
                assignee: case.header.assignee_id.as_deref().map(|id| held.show(id)),
                candidates: held.team_for(subject, true),
                takes: (Some(held.viewer) != subject).then(|| held.viewer.to_string()),
                review: case
                    .header
                    .review_at
                    .map(|date| date.format("%Y-%m-%d").to_string())
                    .unwrap_or_default(),
                shortcuts: review_shortcuts(held.zone),
            },
            referent: referent(case, held),
            thread: case.has_tracking_code.then(|| Thread {
                hidden: text_with(
                    "wb_thread_hidden",
                    &[("count", &case.reporter_messages.len().to_string())],
                ),
                messages: case
                    .reporter_messages
                    .iter()
                    .map(|message| shown_message(message, held.zone))
                    .collect(),
            }),
            tabs: [
                Tab {
                    id: "timeline",
                    label: text("wb_detail_timeline"),
                    icon: "clock",
                    count: None,
                },
                Tab {
                    id: "tasks",
                    label: text("wb_tasks_title"),
                    icon: "check-square",
                    count: (total > 0).then(|| format!("{done}/{total}")),
                },
                Tab {
                    id: "documents",
                    label: text("wb_attachments_title"),
                    icon: "paperclip",
                    count: (!case.attachments.is_empty())
                        .then(|| case.attachments.len().to_string()),
                },
            ],
            timeline: Timeline {
                entries: entries(case, held),
                colleagues: held.team_for(subject, false),
            },
            tasks: Tasks {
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
                may_add: held.may_write && total < MOST_TASKS,
                plans: held
                    .custom
                    .task_plans
                    .iter()
                    .map(|plan| Member {
                        id: plan.id.clone(),
                        name: format!("{} ({})", plan.label, plan.tasks.len()),
                    })
                    .collect(),
            },
            documents: Documents {
                hidden: text_with(
                    "wb_discreet_attachments_hidden",
                    &[("count", &case.attachments.len().to_string())],
                ),
                documents: case.attachments.iter().map(document).collect(),
                may_add: held.may_write && case.attachments.len() < MOST_DOCUMENTS,
            },
        }
    }
}

fn shown_message(message: &ReporterMessage, zone: &Tz) -> Said {
    let from = if message.from_reporter {
        text("wb_thread_from_reporter")
    } else {
        text("wb_thread_from_cell")
    };
    Said {
        is_reporter: message.from_reporter,
        by: format!("{from} · {}", date_and_time(&message.created_at, zone)),
        content: message.content.clone(),
    }
}
