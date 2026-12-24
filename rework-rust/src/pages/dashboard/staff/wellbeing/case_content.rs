//! What a case holds besides its summary: who follows it and when the cell
//! looks at it again, the referent of the network, what was written with who
//! reported it, its history, its tasks and its documents.
use chrono_tz::Tz;
use runique::prelude::*;

use super::labels;
use super::saved::{
    Attachment, CaseItem, Customization, Event, NetworkPool, Note, ReporterMessage, Task,
    TeamMember,
};
use crate::pages::dashboard::shared::{
    form_choices::Identity,
    shown_members::{MemberFiles, ShownMember},
    translated_texts::{date_and_time, day, text, text_with},
};

/// Days offered in one click for the next look at a case.
const REVIEW_IN_DAYS: [u64; 3] = [3, 7, 30];
/// The author of a note corrects it for this long, as the bot allows it.
const NOTE_CORRECTED_FOR: chrono::Duration = chrono::Duration::hours(48);
/// The most a case holds, as the bot counts them.
const MOST_TASKS: usize = 30;
const MOST_DOCUMENTS: usize = 20;

/// As `wb_case_content` of `components/wellbeing/case_content.html` takes it.
#[derive(Serialize)]
pub struct Content {
    follow_up: FollowUp,
    /// `None` out of a network, unless the case has a referent there already.
    referent: Option<Referent>,
    /// `None` when who reported it kept no code to write with the cell.
    thread: Option<Thread>,
    tabs: [DetailTab; 3],
    timeline: Timeline,
    tasks: Tasks,
    documents: Documents,
}

#[derive(Serialize)]
struct DetailTab {
    id: &'static str,
    label: String,
    icon: &'static str,
    count: Option<String>,
}

#[derive(Serialize)]
struct Member {
    id: String,
    name: String,
}

#[derive(Serialize)]
struct FollowUp {
    assignee: Option<ShownMember>,
    /// The cell without the member the case is about.
    candidates: Vec<Member>,
    /// The viewer, who takes the case in one click unless it is about them.
    takes: Option<String>,
    /// The day the cell looks at it again, as a date field takes it.
    review: String,
    shortcuts: Vec<Shortcut>,
}

#[derive(Serialize)]
pub struct Shortcut {
    /// That day in the server's timezone, as a date field takes it.
    date: String,
    label: String,
}

/// The days offered in one click for the next look at a case.
pub fn review_shortcuts(zone: &Tz) -> Vec<Shortcut> {
    let today = Utc::now().with_timezone(zone).date_naive();
    REVIEW_IN_DAYS
        .into_iter()
        .map(|days| Shortcut {
            date: (today + chrono::Days::new(days)).to_string(),
            label: text_with("wb_review_in_days", &[("days", &days.to_string())]),
        })
        .collect()
}

#[derive(Serialize)]
struct Referent {
    is_set: bool,
    /// `None` while their cell no longer shares with the network.
    current: Option<NetworkName>,
    candidates: Vec<NetworkChoice>,
}

#[derive(Serialize)]
struct NetworkName {
    name: String,
    guild: String,
}

#[derive(Serialize)]
struct NetworkChoice {
    user_id: String,
    guild_id: String,
    label: String,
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

#[derive(Serialize)]
struct Timeline {
    /// The latest first.
    entries: Vec<Entry>,
    /// The colleagues a note may be told to.
    colleagues: Vec<Member>,
}

/// A note, or something done to the case.
#[derive(Serialize)]
struct Entry {
    id: String,
    by: String,
    at: String,
    day: String,
    note: Option<Written>,
    /// What was done, for what isn't a note.
    done: String,
    /// The member the case was given to.
    given_to: Option<ShownMember>,
}

#[derive(Serialize)]
struct Written {
    content: String,
    edited: Option<String>,
    original: Option<String>,
    may_edit: bool,
}

#[derive(Serialize)]
struct Tasks {
    total: usize,
    done: usize,
    percent: usize,
    progress: String,
    tasks: Vec<Planned>,
    may_add: bool,
    plans: Vec<Member>,
}

#[derive(Serialize)]
struct Planned {
    id: String,
    label: String,
    is_done: bool,
    by: String,
    due: Option<String>,
    is_late: bool,
}

#[derive(Serialize)]
struct Documents {
    documents: Vec<Document>,
    /// What stands for them while the page is kept discreet.
    hidden: String,
    may_add: bool,
}

#[derive(Serialize)]
struct Document {
    id: String,
    label: String,
    /// `None` for a link that isn't one to Google Drive, as one the bot could
    /// no longer read.
    href: Option<String>,
    by: String,
    removes: String,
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
                    .map(|message| said(message, held.zone))
                    .collect(),
            }),
            tabs: [
                DetailTab {
                    id: "timeline",
                    label: text("wb_detail_timeline"),
                    icon: "clock",
                    count: None,
                },
                DetailTab {
                    id: "tasks",
                    label: text("wb_tasks_title"),
                    icon: "check-square",
                    count: (total > 0).then(|| format!("{done}/{total}")),
                },
                DetailTab {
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

fn referent(case: &CaseItem, held: &Held<'_>) -> Option<Referent> {
    let set = case.network_referent_id.as_deref();
    let candidates = held.pool.map_or(&[][..], |pool| &pool.candidates[..]);
    if set.is_none() && !held.pool.is_some_and(|pool| pool.available) {
        return None;
    }
    Some(Referent {
        is_set: set.is_some(),
        current: candidates
            .iter()
            .find(|entry| {
                Some(entry.user_id.as_str()) == set
                    && Some(entry.guild_id.as_str()) == case.network_referent_guild_id.as_deref()
            })
            .map(|entry| NetworkName {
                name: entry.name.clone(),
                guild: entry.guild_name.clone(),
            }),
        candidates: candidates
            .iter()
            .map(|entry| NetworkChoice {
                user_id: entry.user_id.clone(),
                guild_id: entry.guild_id.clone(),
                label: text_with(
                    "wb_network_referent_option",
                    &[
                        ("name", &entry.name),
                        ("guild", &entry.guild_name),
                        ("count", &entry.active.to_string()),
                    ],
                ),
            })
            .collect(),
    })
}

fn said(message: &ReporterMessage, zone: &Tz) -> Said {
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

/// The notes and what was done, the latest first. Writing a note is in the
/// history twice, so the entry that only says so is left out.
fn entries(case: &CaseItem, held: &Held<'_>) -> Vec<Entry> {
    let now = Utc::now();
    let notes = case
        .notes
        .iter()
        .map(|note| (note.created_at, written(note, held, &now)));
    let done = case
        .events
        .iter()
        .filter(|event| event.kind != "NOTE")
        .map(|event| (event.created_at, done(event, held)));
    let mut entries: Vec<_> = notes.chain(done).collect();
    entries.sort_by(|(one, _), (other, _)| other.cmp(one));
    entries.into_iter().map(|(_, entry)| entry).collect()
}

fn written(note: &Note, held: &Held<'_>, now: &DateTime<Utc>) -> Entry {
    Entry {
        id: note.id.clone(),
        by: note.author_name.clone(),
        at: date_and_time(&note.created_at, held.zone),
        day: day(&note.created_at, held.zone),
        note: Some(Written {
            content: note.content.clone(),
            edited: note.edited_at.map(|date| {
                text_with(
                    "wb_note_edited",
                    &[("date", &date_and_time(&date, held.zone))],
                )
            }),
            original: note.original_content.clone(),
            may_edit: held.may_write
                && note.author_id == held.viewer
                && *now - note.created_at < NOTE_CORRECTED_FOR,
        }),
        done: String::new(),
        given_to: None,
    }
}

fn done(event: &Event, held: &Held<'_>) -> Entry {
    Entry {
        id: event.id.clone(),
        by: event.actor_name.clone(),
        at: date_and_time(&event.created_at, held.zone),
        day: day(&event.created_at, held.zone),
        note: None,
        done: labels::event(event, held.zone),
        given_to: event
            .to_value
            .as_deref()
            .filter(|id| event.kind == "ASSIGNEE" && !id.is_empty())
            .map(|id| held.show(id)),
    }
}

fn planned(task: &Task, zone: &Tz) -> Planned {
    Planned {
        id: task.id.clone(),
        label: task.label.clone(),
        is_done: task.done_at.is_some(),
        by: task.created_by_name.clone(),
        due: task
            .due_at
            .map(|date| text_with("wb_tasks_due", &[("date", &day(&date, zone))])),
        is_late: task.done_at.is_none()
            && task
                .due_at
                .is_some_and(|date| date.date_naive() < Utc::now().date_naive()),
    }
}

fn document(attachment: &Attachment) -> Document {
    let is_on_drive = ["https://drive.google.com/", "https://docs.google.com/"]
        .iter()
        .any(|start| attachment.url.starts_with(start));
    Document {
        id: attachment.id.clone(),
        label: attachment.label.clone(),
        href: is_on_drive.then(|| attachment.url.clone()),
        by: attachment.added_by_name.clone(),
        removes: text_with("wb_attachment_remove", &[("name", &attachment.label)]),
    }
}
