//! The journal of the runs.
use std::collections::HashMap;

use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use runique::prelude::*;

use super::catalog::{CATALOG, catalog_text};
use pages_core::dashboard::shared::forms::form_choices::SelectOption;
use pages_core::dashboard::shared::writing::translated_texts::{day_and_time, text, text_with};

/// How many runs a page of the journal holds, as `EXECUTIONS_PAGE`.
pub const RUNS_PAGE: usize = 25;

#[derive(Deserialize)]
pub(super) struct Runs {
    #[serde(default)]
    pub(super) executions: Vec<Run>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Run {
    pub(super) id: String,
    workflow_id: String,
    status: String,
    error: Option<String>,
    resume_at: Option<DateTime<Utc>>,
    pub(super) started_at: DateTime<Utc>,
    failed_step: Option<String>,
}

#[derive(Serialize)]
pub(super) struct Journal {
    pub(super) statuses: Vec<SelectOption>,
    pub(super) workflows: Vec<SelectOption>,
    pub(super) rows: Vec<ShownRun>,
    pub(super) is_filtered: bool,
    /// The address of the runs that follow.
    pub(super) more: Option<String>,
}

#[derive(Serialize)]
pub(super) struct ShownRun {
    pub(super) id: String,
    workflow_id: String,
    status: String,
    tone: &'static str,
    pub(super) name: String,
    resume: Option<String>,
    started: String,
    error: Option<String>,
    failed_step: Option<String>,
}

/// The statuses of a run, in the order of `STATUS_META`, with their tone.
pub const RUN_STATUSES: [(&str, &str, &str); 5] = [
    ("COMPLETED", "wf_exec_status_completed", "success"),
    ("FAILED", "wf_exec_status_failed", "error"),
    ("WAITING", "wf_exec_status_waiting", "warning"),
    ("RUNNING", "wf_exec_status_running", "info"),
    ("CANCELLED", "wf_exec_status_cancelled", "muted"),
];

/// The name of the step that failed, unless the error already starts with it:
/// the bot puts the French name of an action before its errors.
pub fn failed_step(step: Option<&str>, error: Option<&str>) -> Option<String> {
    let step = step?;
    let known = CATALOG.steps.get(step);
    let said = known.map_or(step, |known| known.said_by_bot.as_str());
    if error.is_some_and(|error| error.starts_with(said)) {
        return None;
    }
    Some(known.map_or_else(|| step.to_string(), |known| catalog_text(&known.label)))
}

pub(super) fn shown_run(run: Run, names: &HashMap<String, String>, zone: &Tz) -> ShownRun {
    let (label, tone) = RUN_STATUSES
        .iter()
        .find(|(status, ..)| *status == run.status)
        .map_or(("wf_exec_status_cancelled", "muted"), |(_, label, tone)| {
            (*label, *tone)
        });
    ShownRun {
        failed_step: failed_step(run.failed_step.as_deref(), run.error.as_deref())
            .map(|step| text_with("wf_exec_failed_step", &[("step", &step)])),
        name: names
            .get(&run.workflow_id)
            .cloned()
            .unwrap_or_else(|| run.workflow_id.clone()),
        resume: run
            .resume_at
            .filter(|_| run.status == "WAITING")
            .map(|at| text_with("wf_exec_resume_at", &[("date", &day_and_time(&at, zone))])),
        started: day_and_time(&run.started_at, zone),
        status: text(label),
        tone,
        id: run.id,
        workflow_id: run.workflow_id,
        error: run.error.filter(|error| !error.is_empty()),
    }
}
