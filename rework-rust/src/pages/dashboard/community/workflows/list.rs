//! The list of the automations and the journal of their runs, as the list of
//! `Workflows.svelte`. What the catalogue holds comes from `catalog.json`, its
//! texts from `locales/{fr,en}/workflows.json`: `scripts/workflow_from_shared.mjs`
//! writes them from the files the bot reads.
use std::{collections::HashMap, sync::LazyLock};

use chrono::{DateTime, Duration, Utc};
use chrono_tz::Tz;
use runique::prelude::serde_json;
use runique::{
    prelude::*,
    translation::{Lang, t},
};

use crate::guild::workflows;
use crate::guild::workflows::executions;
use crate::pages::dashboard::shared::route_answers::{query_in, read_answer};
use crate::pages::dashboard::shared::{
    member_visit::Visit,
    page_links::query_of,
    translated_texts::{day_and_time, text, text_with},
};

/// How many runs a page of the journal holds, as `EXECUTIONS_PAGE`.
pub const RUNS_PAGE: usize = 25;
/// An automation switched on that never ran is only pointed at after a day.
const SILENT_AFTER_HOURS: i64 = 24;

#[derive(Deserialize)]
pub struct Catalog {
    triggers: HashMap<String, Trigger>,
    steps: HashMap<String, Step>,
    paused: Vec<String>,
    pub templates: Vec<Template>,
}

#[derive(Deserialize)]
struct Trigger {
    /// The key of its text, in `workflows.json`.
    sentence: String,
    icon: String,
}

#[derive(Deserialize)]
struct Step {
    /// The key of its text, in `workflows.json`.
    label: String,
    /// The French name the bot writes at the start of its errors.
    said_by_bot: String,
}

#[derive(Deserialize)]
pub struct Template {
    pub id: String,
    pub icon: String,
}

pub static CATALOG: LazyLock<Catalog> = LazyLock::new(|| {
    serde_json::from_str(include_str!("catalog.json"))
        .expect("catalog.json, written by scripts/workflow_from_shared.mjs")
});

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

#[derive(Deserialize)]
struct Runs {
    #[serde(default)]
    executions: Vec<Run>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Run {
    id: String,
    workflow_id: String,
    status: String,
    error: Option<String>,
    resume_at: Option<DateTime<Utc>>,
    started_at: DateTime<Utc>,
    failed_step: Option<String>,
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
    icon: String,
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

#[derive(Serialize)]
struct Journal {
    statuses: Vec<Picked>,
    workflows: Vec<Picked>,
    rows: Vec<ShownRun>,
    is_filtered: bool,
    /// The address of the runs that follow.
    more: Option<String>,
}

#[derive(Serialize)]
struct Picked {
    value: String,
    label: String,
    picked: bool,
}

#[derive(Serialize)]
struct ShownRun {
    id: String,
    workflow_id: String,
    status: String,
    tone: &'static str,
    name: String,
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

/// A text of the catalogue, in French when the visitor's language lacks it.
fn catalog_text(name: &str) -> String {
    let key = format!("workflows.{name}");
    let found = t(&key);
    if found == key {
        Lang::from("fr").get(&key).into_owned()
    } else {
        found.into_owned()
    }
}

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

pub async fn load(visit: &Visit, asked: &Asked, here: &str, zone: &Tz) -> Option<List> {
    let run_status = asked
        .run_status
        .clone()
        .filter(|status| RUN_STATUSES.iter().any(|(each, ..)| each == status))
        .unwrap_or_default();
    let run_workflow = asked.run_workflow.clone().unwrap_or_default();
    let mut runs_path = format!("/workflows/executions?take={RUNS_PAGE}");
    if !run_status.is_empty() {
        runs_path.push_str(&format!("&status={run_status}"));
    }
    if !run_workflow.is_empty() {
        runs_path.push_str(&format!(
            "&workflowId={}",
            urlencoding::encode(&run_workflow)
        ));
    }
    if let Some(before) = &asked.before {
        runs_path.push_str(&format!("&before={}", urlencoding::encode(before)));
    }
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
    let active = workflows.iter().filter(|workflow| workflow.enabled).count();
    let filters = [
        ("all", "wf_filter_all", workflows.len()),
        ("active", "wf_filter_active", active),
        ("inactive", "wf_filter_paused", workflows.len() - active),
    ]
    .into_iter()
    .map(|(value, label, count)| Filter {
        label: format!("{} ({count})", text(label)),
        value,
    })
    .collect();

    let now = Utc::now();
    let names: HashMap<String, String> = workflows
        .iter()
        .map(|workflow| (workflow.id.clone(), workflow.name.clone()))
        .collect();
    let shown = workflows
        .iter()
        .map(|workflow| {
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
                let rate = (workflow.success_count as f64 / workflow.run_count as f64 * 100.0)
                    .round() as i64;
                text_with("wf_success_rate", &[("n", &rate.to_string())])
            });
            Shown {
                words,
                id: workflow.id.clone(),
                name: workflow.name.clone(),
                description: workflow
                    .description
                    .clone()
                    .filter(|description| !description.is_empty()),
                is_known: trigger.is_some(),
                sentence: sentence.unwrap_or_else(|| {
                    text_with("wf_trigger_unknown", &[("type", &workflow.trigger_type)])
                }),
                icon: trigger
                    .map_or_else(|| "alert-triangle".into(), |trigger| trigger.icon.clone()),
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
                last_error: workflow
                    .last_error
                    .clone()
                    .filter(|error| !error.is_empty()),
                failures: address("FAILED", &workflow.id),
            }
        })
        .collect();

    let has_more = runs.len() == RUNS_PAGE;
    let journal = Journal {
        statuses: RUN_STATUSES
            .iter()
            .map(|(value, label, _)| Picked {
                value: String::from(*value),
                label: text(label),
                picked: run_status == *value,
            })
            .collect(),
        workflows: workflows
            .iter()
            .map(|workflow| Picked {
                value: workflow.id.clone(),
                label: workflow.name.clone(),
                picked: run_workflow == workflow.id,
            })
            .collect(),
        more: runs.last().filter(|_| has_more).map(|run| {
            let here = address(&run_status, &run_workflow);
            let mark = if here.contains('?') { '&' } else { '?' };
            let before = run.started_at.to_rfc3339();
            format!("{here}{mark}before={}", urlencoding::encode(&before))
        }),
        rows: runs
            .into_iter()
            .map(|run| shown_run(run, &names, zone))
            .collect(),
        is_filtered: !run_status.is_empty() || !run_workflow.is_empty(),
    };
    Some(List {
        filters,
        shown,
        runs: journal,
    })
}

fn shown_run(run: Run, names: &HashMap<String, String>, zone: &Tz) -> ShownRun {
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
