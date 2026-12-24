//! What is planned for a case, and its documents.
use chrono_tz::Tz;
use runique::prelude::*;

use super::follow_up::Member;
use crate::saved::{Attachment, Task};
use pages_core::dashboard::shared::writing::translated_texts::{day, text_with};

/// The most a case holds, as the bot counts them.
pub(super) const MOST_TASKS: usize = 30;

pub(super) const MOST_DOCUMENTS: usize = 20;

#[derive(Serialize)]
pub(super) struct Tasks {
    pub(super) total: usize,
    pub(super) done: usize,
    pub(super) percent: usize,
    pub(super) progress: String,
    pub(super) tasks: Vec<Planned>,
    pub(super) may_add: bool,
    pub(super) plans: Vec<Member>,
}

#[derive(Serialize)]
pub(super) struct Planned {
    pub(super) id: String,
    pub(super) label: String,
    is_done: bool,
    by: String,
    due: Option<String>,
    is_late: bool,
}

#[derive(Serialize)]
pub(super) struct Documents {
    pub(super) documents: Vec<Document>,
    /// What stands for them while the page is kept discreet.
    pub(super) hidden: String,
    pub(super) may_add: bool,
}

#[derive(Serialize)]
pub(super) struct Document {
    pub(super) id: String,
    pub(super) label: String,
    /// `None` for a link that isn't one to Google Drive, as one the bot could
    /// no longer read.
    href: Option<String>,
    by: String,
    removes: String,
}

pub(super) fn planned(task: &Task, zone: &Tz) -> Planned {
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

pub(super) fn document(attachment: &Attachment) -> Document {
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
