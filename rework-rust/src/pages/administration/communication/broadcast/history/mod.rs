//! The announcements already sent or waiting for their time, and what became of
//! the one opened beside them.
mod report;

use runique::prelude::*;

use super::{PATH, answers::Log};
use crate::layout::figures::ZONE;
use pages_core::dashboard::shared::{
    page::page_links::query_of,
    writing::{
        local_dates::{LocalDate, Written},
        translated_texts::{number, text, text_with},
    },
};

pub use report::Report;

const SCHEDULED: &str = "SCHEDULED";

/// The servers named under the results of a poll.
const NAMED_SERVERS: usize = 5;

/// The status of an announcement, or of its delivery on a server.
#[derive(Serialize)]
struct Status {
    label: String,
    tone: &'static str,
}

#[derive(Serialize)]
pub struct History {
    /// Why it couldn't be read.
    failure: Option<String>,
    rows: Vec<Row>,
}

#[derive(Serialize)]
struct Row {
    id: String,
    title: String,
    message: String,
    color: String,
    has_image: bool,
    status: Status,
    /// What the table is sorted by.
    status_key: String,
    succeeded_count: i64,
    created_at: i64,
    is_scheduled: bool,
    scheduled: Option<LocalDate>,
    succeeded: String,
    failed: String,
    has_failures: bool,
    total: String,
    date: LocalDate,
    username: Option<String>,
    /// The address of its report.
    opens: String,
    /// Asked before it is cancelled.
    cancel_question: String,
}

fn moment(date: &DateTime<Utc>) -> LocalDate {
    LocalDate::of(date, Written::DayAndTime, &ZONE)
}

fn status_of(status: &str) -> Status {
    let (said, tone) = match status {
        "SENT" => ("adm_announce_sent", "success"),
        "SENDING" => ("adm_announce_pending", "info"),
        SCHEDULED => ("cns_bc_st_scheduled", "warning"),
        "CANCELLED" => ("camp_status_cancelled", "neutral"),
        "FAILED" => ("adm_announce_failed", "danger"),
        "DRAFT" => ("camp_status_draft", "neutral"),
        other => {
            return Status {
                label: other.to_string(),
                tone: "neutral",
            };
        }
    };
    Status {
        label: text(said),
        tone,
    }
}

fn delivery_status(status: &str) -> Status {
    let (said, tone) = match status {
        "SENT" => ("cns_bc_rep_sent", "success"),
        "FAILED" => ("adm_announce_failed", "danger"),
        _ => ("cns_bc_rep_skipped", "warning"),
    };
    Status {
        label: text(said),
        tone,
    }
}

impl History {
    pub fn of(read: &Result<Vec<Log>, String>) -> Self {
        Self {
            failure: read.as_ref().err().cloned(),
            rows: read
                .as_deref()
                .unwrap_or_default()
                .iter()
                .map(Row::of)
                .collect(),
        }
    }

    pub fn scheduled(&self) -> usize {
        Iterator::count(self.rows.iter().filter(|row| row.is_scheduled))
    }
}

impl Row {
    fn of(log: &Log) -> Self {
        let title = log.draft.title.clone().unwrap_or_default();
        let is_scheduled = log.status == SCHEDULED;
        let scheduled = log.scheduled_at.as_ref().filter(|_| is_scheduled);
        let image = log.draft.image_url.as_deref();
        Self {
            id: log.id.clone(),
            message: log.draft.message.clone(),
            color: log.draft.color.clone(),
            has_image: image.is_some_and(|image| !image.is_empty()),
            status: status_of(&log.status),
            status_key: log.status.clone(),
            succeeded_count: log.success_count,
            created_at: log.created_at.timestamp_millis(),
            is_scheduled,
            scheduled: scheduled.map(moment),
            succeeded: number(log.success_count),
            failed: number(log.fail_count),
            has_failures: log.fail_count > 0,
            total: text_with(
                "cns_announcement_targeted",
                &[("n", &number(log.total_targeted))],
            ),
            date: moment(&log.created_at),
            username: log.username.clone().filter(|name| !name.is_empty()),
            opens: format!(
                "{PATH}{}",
                query_of(&[("tab", "history"), ("open", &log.id)])
            ),
            cancel_question: text_with("cns_bc_cancel_ask", &[("title", &title)]),
            title,
        }
    }
}
