//! The copy of a case to print: each page carries the name of who printed it and when.
use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::labels;
use crate::saved::{Attachment, CaseHeader, CaseItem, Customization, Note, Task};
use tools::writing::translated_texts::{Texts, date_and_time, day, labeled, text_with, texts};

/// `/wellbeing/cases/{id}/export`: the printing is written in the history.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Export {
    item: CaseItem,
    exported_by: String,
    exported_at: DateTime<Utc>,
}

/// What `pages/dashboard/staff/wellbeing_printed_copy.html` shows.
#[derive(Serialize)]
pub struct PrintedCopy<'a> {
    title: &'a str,
    /// Who, what and since when.
    under: String,
    summary: &'a str,
    notes: Vec<PrintedNote<'a>>,
    tasks: Vec<PrintedTask<'a>>,
    documents: Vec<String>,
    /// Written across each page.
    mark: String,
    by: String,
    text: Texts,
}

#[derive(Serialize)]
struct PrintedNote<'a> {
    by: String,
    content: &'a str,
}

#[derive(Serialize)]
struct PrintedTask<'a> {
    label: &'a str,
    is_done: bool,
}

impl<'a> PrintedCopy<'a> {
    pub fn of(export: &'a Export, custom: &Customization, zone: &Tz) -> Self {
        let case = &export.item;
        let name = export.exported_by.as_str();
        let date = date_and_time(&export.exported_at, zone);
        Self {
            title: &case.header.title,
            under: under(&case.header, custom, zone),
            summary: &case.summary,
            notes: case.notes.iter().map(|note| printed(note, zone)).collect(),
            tasks: case.tasks.iter().map(task).collect(),
            documents: case.attachments.iter().map(document).collect(),
            mark: format!("{name} · {date}"),
            by: text_with("wb_export_footer", &[("name", name), ("date", &date)]),
            text: texts(&[
                "wb_attachments_title",
                "wb_export_notes",
                "wb_summary",
                "wb_tasks_title",
            ]),
        }
    }
}

fn under(case: &CaseHeader, custom: &Customization, zone: &Tz) -> String {
    [
        case.subject_name.as_str(),
        &labels::category(custom, &case.category),
        &labels::status(&case.status),
        &labels::severity(&case.severity),
        &day(&case.created_at, zone),
    ]
    .join(" · ")
}

fn printed<'a>(note: &'a Note, zone: &Tz) -> PrintedNote<'a> {
    let date = date_and_time(&note.created_at, zone);
    PrintedNote {
        by: format!("{} · {date}", note.author_name),
        content: &note.content,
    }
}

fn task(task: &Task) -> PrintedTask<'_> {
    PrintedTask {
        label: &task.label,
        is_done: task.done_at.is_some(),
    }
}

fn document(attachment: &Attachment) -> String {
    labeled(&attachment.label, &attachment.url)
}
