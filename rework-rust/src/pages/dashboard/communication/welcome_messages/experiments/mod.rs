//! The tests of the welcome: several versions of its message given at random
//! to the newcomers, then compared on who stays and who starts talking.
mod results;

use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::answer::{Experiment, Experiments, Results, Variant};
use dashboard_frame::visit::member_visit::Visit;
use guild_welcome_experiments as welcome_experiments;
use results::{METRICS, ResultsShown, USUAL_METRIC, metric_label, results_of, table};
use tools::{
    answers::route_answers::{path_with, read_answer},
    forms::form_choices::SelectOption,
    writing::translated_texts::{day, decimal, text, text_with},
};

/// At most four versions, the control first.
const KEYS: [&str; 4] = ["A", "B", "C", "D"];

const USUAL_WEIGHT: f64 = 50.0;

const NONE: &str = "—";

/// What `components/welcome/experiments.html` shows.
#[derive(Serialize)]
pub struct ExperimentsTab {
    can_edit: bool,
    /// Without a welcome message, a test has nothing to send.
    welcome_is_off: bool,
    cards: Vec<Card>,
    /// The fields of a new test.
    blank: Draft,
    most_variants: usize,
    /// The tests, without results open.
    here: String,
    /// The test whose results are open, if any.
    results: Option<ResultsShown>,
}

#[derive(Serialize)]
struct Card {
    id: String,
    name: String,
    status: String,
    /// The tone of its `badge`.
    tone: &'static str,
    /// Since when it runs: the browser writes the day its own way, where the server is.
    since: Option<String>,
    zone: &'static str,
    hypothesis: String,
    summary: String,
    results: Option<String>,
    is_open: bool,
    is_draft: bool,
    is_running: bool,
    /// One test runs at a time.
    may_start: bool,
    deletes: String,
    draft: Option<Draft>,
}

/// What the window of a test holds.
#[derive(Serialize)]
struct Draft {
    name: String,
    hypothesis: String,
    metrics: Vec<SelectOption>,
    variants: Vec<VariantFields>,
}

#[derive(Serialize)]
pub struct VariantFields {
    /// Its number, which its fields are named by.
    at: usize,
    name: String,
    weight: String,
    message: String,
    /// `null` for what the server does, `true` or `false`.
    image: &'static str,
    /// `null` or `false`.
    thread: &'static str,
}

pub async fn load(
    visit: &Visit,
    listed: Experiments,
    zone: &Tz,
    here: &str,
    asked: Option<&str>,
) -> ExperimentsTab {
    let has_running = listed
        .experiments
        .iter()
        .any(|experiment| experiment.status == "RUNNING");
    let open = asked.and_then(|id| listed.experiments.iter().find(|each| each.id == id));
    let results = match open {
        Some(experiment) => {
            let read = read_answer::<Results>(async {
                welcome_experiments::read_results(
                    visit.engine(),
                    visit.member.clone(),
                    path_with("experiment_id", &experiment.id)?,
                )
                .await
            })
            .await;
            Some(ResultsShown {
                address: results_of(here, &experiment.id),
                title: text_with("wx_results_title", &[("name", &experiment.name)]),
                table: read.map(|results| table(experiment, &results, listed.can_edit)),
            })
        }
        None => None,
    };
    let now = &listed.welcome;
    ExperimentsTab {
        can_edit: listed.can_edit,
        here: here.to_string(),
        welcome_is_off: !now.welcome_enabled
            || now
                .welcome_channel_id
                .as_deref()
                .unwrap_or_default()
                .is_empty(),
        cards: listed
            .experiments
            .iter()
            .map(|experiment| {
                card(
                    experiment,
                    zone,
                    here,
                    open.is_some_and(|open| open.id == experiment.id),
                    has_running,
                )
            })
            .collect(),
        blank: Draft {
            name: String::new(),
            hypothesis: String::new(),
            metrics: metrics(USUAL_METRIC),
            variants: vec![
                VariantFields {
                    name: text("wx_control_name"),
                    ..new_variant(0, 0)
                },
                VariantFields {
                    message: now.welcome_message.clone().unwrap_or_default(),
                    ..new_variant(1, 1)
                },
            ],
        },
        most_variants: KEYS.len(),
        results,
    }
}

/// The version `at`, named after the letter of its `place`.
pub fn new_variant(at: usize, place: usize) -> VariantFields {
    let key = KEYS.get(place).copied().unwrap_or_default();
    VariantFields {
        at,
        name: text_with("wx_variant_name", &[("key", key)]),
        weight: decimal(USUAL_WEIGHT, 0),
        message: String::new(),
        image: "null",
        thread: "null",
    }
}

fn metrics(picked: &str) -> Vec<SelectOption> {
    METRICS
        .into_iter()
        .map(|(metric, label)| SelectOption::of(metric, label, metric == picked))
        .collect()
}

fn card(experiment: &Experiment, zone: &Tz, here: &str, is_open: bool, has_running: bool) -> Card {
    let is_draft = experiment.status == "DRAFT";
    let is_running = experiment.status == "RUNNING";
    let winner = experiment
        .variants
        .iter()
        .find(|variant| Some(&variant.key) == experiment.winner_key.as_ref());
    let (status, tone) = if is_running {
        let since = experiment
            .started_at
            .map_or_else(|| NONE.to_string(), |date| day(&date, zone));
        (
            text_with("wx_status_running", &[("date", &since)]),
            "success",
        )
    } else if is_draft {
        (text("wx_status_draft"), "warning")
    } else if let Some(winner) = winner {
        (
            text_with("wx_status_shipped", &[("name", &winner.name)]),
            "primary",
        )
    } else {
        (text("wx_status_stopped"), "neutral")
    };
    let given = |variant: &Variant| experiment.assigned.get(&variant.key).copied().unwrap_or(0);
    let versions: Vec<String> = experiment
        .variants
        .iter()
        .map(|variant| format!("{} {} ({})", variant.key, variant.name, given(variant)))
        .collect();
    let total: i64 = experiment.variants.iter().map(given).sum();
    Card {
        id: experiment.id.clone(),
        name: experiment.name.clone(),
        status,
        tone,
        since: experiment
            .started_at
            .filter(|_| is_running)
            .map(|date| date.to_rfc3339()),
        zone: zone.name(),
        hypothesis: experiment.hypothesis.clone().unwrap_or_default(),
        summary: format!(
            "{} · {}",
            metric_label(&experiment.primary_metric),
            versions.join(" · ")
        ),
        results: (total > 0 || !is_draft).then(|| results_of(here, &experiment.id)),
        is_open,
        is_draft,
        is_running,
        may_start: !has_running,
        deletes: [
            text_with("wx_delete_title", &[("name", &experiment.name)]),
            text("wx_delete_desc"),
        ]
        .join("\n\n"),
        draft: is_draft.then(|| Draft {
            name: experiment.name.clone(),
            hypothesis: experiment.hypothesis.clone().unwrap_or_default(),
            metrics: metrics(&experiment.primary_metric),
            variants: experiment
                .variants
                .iter()
                .enumerate()
                .map(|(at, variant)| VariantFields {
                    at,
                    name: variant.name.clone(),
                    weight: variant.weight.to_string(),
                    message: variant.message.clone().unwrap_or_default(),
                    image: match variant.image_enabled {
                        None => "null",
                        Some(true) => "true",
                        Some(false) => "false",
                    },
                    thread: if variant.thread_enabled == Some(false) {
                        "false"
                    } else {
                        "null"
                    },
                })
                .collect(),
        }),
    }
}
