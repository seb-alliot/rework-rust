//! What is planned for a case, and its documents.
use runique::chrono_tz::Tz;
use runique::prelude::*;

use crate::saved::{Attachment, Task};
use tools::writing::translated_texts::{day, text_with};

/// The most a case holds, as the bot counts them.
pub(super) const MOST_TASKS: usize = 30;

pub(super) const MOST_DOCUMENTS: usize = 20;

#[derive(Serialize)]
pub(super) struct Tasks<'a> {
    pub(super) total: usize,
    pub(super) done: usize,
    pub(super) percent: usize,
    pub(super) progress: String,
    pub(super) tasks: Vec<Planned<'a>>,
    pub(super) may_add: bool,
    pub(super) plans: Vec<Plan<'a>>,
}

/// A plan of tasks the cell adds in one go, with how many it holds.
#[derive(Serialize)]
pub(super) struct Plan<'a> {
    pub(super) id: &'a str,
    pub(super) name: String,
}

#[derive(Serialize)]
pub(super) struct Planned<'a> {
    id: &'a str,
    label: &'a str,
    is_done: bool,
    by: &'a str,
    due: Option<String>,
    is_late: bool,
}

#[derive(Serialize)]
pub(super) struct Documents<'a> {
    pub(super) documents: Vec<Document<'a>>,
    /// What stands for them while the page is kept discreet.
    pub(super) hidden: String,
    pub(super) may_add: bool,
}

#[derive(Serialize)]
pub(super) struct Document<'a> {
    id: &'a str,
    label: &'a str,
    /// `None` for a link that isn't one to Google Drive, as one the bot could
    /// no longer read.
    href: Option<&'a str>,
    by: &'a str,
    removes: String,
}

pub(super) fn planned<'a>(task: &'a Task, zone: &Tz) -> Planned<'a> {
    Planned {
        id: &task.id,
        label: &task.label,
        is_done: task.done_at.is_some(),
        by: &task.created_by_name,
        due: task
            .due_at
            .map(|date| text_with("wb_tasks_due", &[("date", &day(&date, zone))])),
        is_late: task.done_at.is_none()
            && task
                .due_at
                .is_some_and(|date| date.date_naive() < Utc::now().date_naive()),
    }
}

pub(super) fn document(attachment: &Attachment) -> Document<'_> {
    let is_on_drive = ["https://drive.google.com/", "https://docs.google.com/"]
        .iter()
        .any(|start| attachment.url.starts_with(start));
    Document {
        id: &attachment.id,
        label: &attachment.label,
        href: is_on_drive.then_some(attachment.url.as_str()),
        by: &attachment.added_by_name,
        removes: text_with("wb_attachment_remove", &[("name", &attachment.label)]),
    }
}
