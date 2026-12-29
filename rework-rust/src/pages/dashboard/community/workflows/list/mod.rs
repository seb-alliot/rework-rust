//! The list of the automations and the journal of their runs, as the list of
//! `Workflows.svelte`. What the catalogue holds comes from `catalog.json`, its
//! texts from `locales/{fr,en}/workflows.json`: `scripts/workflow_from_shared.mjs`
//! writes them from the files the bot reads.
mod catalog;
mod runs;

use std::collections::HashMap;

use runique::chrono::{DateTime, Duration, Utc};
use runique::chrono_tz::Tz;
use runique::prelude::*;

use catalog::catalog_text;
use dashboard_frame::visit::member_visit::Visit;
use guild_workflows::{self as workflows, executions};
use runs::{Journal, RUN_STATUSES, RUNS_PAGE, Runs, shown_run};
use tools::{
    answers::route_answers::{query_in, read_answer},
    forms::form_choices::SelectOption,
    page::page_links::query_of,
    writing::translated_texts::{day_and_time, text, text_with},
};

pub use catalog::CATALOG;

/// An automation switched on that never ran is only pointed at after a day.
const SILENT_AFTER_HOURS: i64 = 24;

#[derive(Deserialize)]
struct Workflows {
    #[serde(default)]
    workflows: Vec<Workflow>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Workflow {
    id: String,
    name: String,
    description: Option<String>,
    enabled: bool,
    trigger_type: String,
    run_count: i64,
    success_count: i64,
    last_run_at: Option<DateTime<Utc>>,
    last_error: Option<String>,
    updated_at: DateTime<Utc>,
}

/// What the address asks of the journal.
#[derive(Default, Deserialize)]
pub struct Asked {
    pub run_status: Option<String>,
    pub run_workflow: Option<String>,
    /// The journal from there: the start of the last run already shown.
    pub before: Option<String>,
}

#[derive(Serialize)]
pub struct List {
    filters: Vec<Filter>,
    /// All of them: `list_filters.js` hides those its filters leave out.
    shown: Vec<Shown>,
    runs: Journal,
}

#[derive(Serialize)]
struct Filter {
    label: String,
    value: &'static str,
}

#[derive(Serialize)]
struct Shown {
    id: String,
    name: String,
    description: Option<String>,
    sentence: String,
    /// What the search looks in.
    words: String,
    icon: &'static str,
    is_known: bool,
    is_orphaned: bool,
    enabled: bool,
    is_silent: bool,
    runs: String,
    success: Option<String>,
    last: String,
    last_error: Option<String>,
    failures: String,
}

/// The address of the runs `asked` keeps.
fn runs_path(run_status: &str, run_workflow: &str, before: Option<&str>) -> String {
    let mut path = format!("/workflows/executions?take={RUNS_PAGE}");
    let asked = [("status", run_status), ("workflowId", run_workflow)];
    for (name, value) in asked.into_iter().filter(|(_, value)| !value.is_empty()) {
        path.extend(["&", name, "=", &runique::urlencoding::encode(value)]);
    }
    if let Some(before) = before {
        path.extend(["&before=", &runique::urlencoding::encode(before)]);
    }
    path
}

fn filters_over(workflows: &[Workflow]) -> Vec<Filter> {
    let active = workflows.iter().filter(|workflow| workflow.enabled).count();
    [
        ("all", "wf_filter_all", workflows.len()),
        ("active", "wf_filter_active", active),
        ("inactive", "wf_filter_paused", workflows.len() - active),
    ]
    .into_iter()
    .map(|(value, label, count)| Filter {
        label: format!("{} ({count})", text(label)),
        value,
    })
    .collect()
}

/// `failures` is the address of the runs of this one that failed.
fn shown_workflow(workflow: Workflow, failures: String, now: DateTime<Utc>, zone: &Tz) -> Shown {
    let trigger = CATALOG.triggers.get(&workflow.trigger_type);
    let sentence = trigger.map(|trigger| catalog_text(&trigger.sentence));
    let words = [
        workflow.name.as_str(),
        workflow.description.as_deref().unwrap_or_default(),
        sentence.as_deref().unwrap_or(&workflow.trigger_type),
    ]
    .join(" ")
    .to_lowercase();
    let success = (workflow.run_count > 0).then(|| {
        let rate =
            (workflow.success_count as f64 / workflow.run_count as f64 * 100.0).round() as i64;
        text_with("wf_success_rate", &[("n", &rate.to_string())])
    });
    Shown {
        words,
        id: workflow.id,
        name: workflow.name,
        description: workflow.description.filter(|said| !said.is_empty()),
        is_known: trigger.is_some(),
        sentence: sentence.unwrap_or_else(|| {
            text_with("wf_trigger_unknown", &[("type", &workflow.trigger_type)])
        }),
        icon: trigger.map_or("alert-triangle", |trigger| &trigger.icon),
        is_orphaned: CATALOG.paused.contains(&workflow.trigger_type),
        enabled: workflow.enabled,
        is_silent: workflow.enabled
            && workflow.run_count == 0
            && now - workflow.updated_at > Duration::hours(SILENT_AFTER_HOURS),
        runs: text_with("wf_runs", &[("n", &workflow.run_count.to_string())]),
        success,
        last: workflow.last_run_at.map_or_else(
            || text("wf_never_run"),
            |at| text_with("wf_last_run", &[("date", &day_and_time(&at, zone))]),
        ),
        last_error: workflow.last_error.filter(|error| !error.is_empty()),
        failures,
    }
}

pub async fn load(visit: &Visit, asked: &Asked, here: &str, zone: &Tz) -> Option<List> {
    let run_status = asked
        .run_status
        .as_deref()
        .filter(|status| RUN_STATUSES.iter().any(|(each, ..)| each == status))
        .unwrap_or_default();
    let run_workflow = asked.run_workflow.as_deref().unwrap_or_default();
    let runs_path = runs_path(run_status, run_workflow, asked.before.as_deref());
    let (workflows, runs) = tokio::join!(
        read_answer::<Workflows>(workflows::read(visit.engine(), visit.member.clone())),
        read_answer::<Runs>(async {
            executions::read(visit.engine(), visit.member.clone(), query_in(&runs_path)?).await
        })
    );
    let workflows = workflows?.workflows;
    let runs = runs.map(|runs| runs.executions).unwrap_or_default();

    let address = |status: &str, workflow: &str| {
        let filters = query_of(&[("run_status", status), ("run_workflow", workflow)]);
        format!("{here}{filters}")
    };
    let names: HashMap<&str, &str> = workflows
        .iter()
        .map(|workflow| (workflow.id.as_str(), workflow.name.as_str()))
        .collect();
    let has_more = runs.len() == RUNS_PAGE;
    let journal = Journal {
        statuses: RUN_STATUSES
            .iter()
            .map(|(value, label, _)| SelectOption {
                value: String::from(*value),
                label: text(label),
                picked: run_status == *value,
            })
            .collect(),
        workflows: workflows
            .iter()
            .map(|workflow| SelectOption {
                value: workflow.id.clone(),
                label: workflow.name.clone(),
                picked: run_workflow == workflow.id,
            })
            .collect(),
        more: runs.last().filter(|_| has_more).map(|run| {
            let here = address(run_status, run_workflow);
            let mark = if here.contains('?') { '&' } else { '?' };
            let before = run.started_at.to_rfc3339();
            format!(
                "{here}{mark}before={}",
                runique::urlencoding::encode(&before)
            )
        }),
        rows: runs
            .into_iter()
            .map(|run| shown_run(run, &names, zone))
            .collect(),
        is_filtered: !run_status.is_empty() || !run_workflow.is_empty(),
    };
    let now = Utc::now();
    Some(List {
        filters: filters_over(&workflows),
        shown: workflows
            .into_iter()
            .map(|workflow| {
                let failures = address("FAILED", &workflow.id);
                shown_workflow(workflow, failures, now, zone)
            })
            .collect(),
        runs: journal,
    })
}
