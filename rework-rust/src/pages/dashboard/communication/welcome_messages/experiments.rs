//! The tests of the welcome: several versions of its message given at random
//! to the newcomers, then compared on who stays and who starts talking.
use chrono_tz::Tz;
use runique::prelude::*;

use super::answer::{Experiment, Experiments, MetricResult, Results, Variant};
use crate::guild::welcome_experiments;
use crate::pages::dashboard::shared::route_answers::{path_with, read_answer};
use crate::pages::dashboard::shared::{
    form_choices::SelectOption,
    member_visit::Visit,
    translated_texts::{day, decimal, text, text_with},
};

/// What a version is measured on, in the order of the table, with its text.
const METRICS: [(&str, &str); 4] = [
    ("retained_d7", "wx_metric_d7"),
    ("activated_d7", "wx_metric_activated"),
    ("retained_d1", "wx_metric_d1"),
    ("retained_d30", "wx_metric_d30"),
];
const USUAL_METRIC: &str = "retained_d7";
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

#[derive(Serialize)]
struct ResultsShown {
    title: String,
    /// Where they are read again.
    address: String,
    /// None when the bot didn't answer.
    table: Option<Table>,
}

#[derive(Serialize)]
struct Table {
    advice: Advice,
    heads: Vec<Head>,
    rows: Vec<Row>,
}

/// What to make of the figures, in plain words.
#[derive(Serialize)]
struct Advice {
    level: &'static str,
    title: String,
    body: String,
    ship: Option<Ship>,
}

/// Applying a version to the server.
#[derive(Serialize)]
struct Ship {
    test: String,
    version: String,
    question: String,
}

#[derive(Serialize)]
struct Head {
    label: String,
    is_primary: bool,
}

#[derive(Serialize)]
struct Row {
    name: String,
    is_control: bool,
    assigned: i64,
    cells: Vec<Cell>,
    messages: String,
    ship: Option<Ship>,
    is_applied: bool,
}

#[derive(Serialize)]
struct Cell {
    is_primary: bool,
    rate: String,
    measured: String,
    uplift: Option<Uplift>,
    chance: Option<Chance>,
}

/// How far from the control.
#[derive(Serialize)]
struct Uplift {
    text: String,
    /// `up`, `down` or `even`.
    way: &'static str,
}

#[derive(Serialize)]
struct Chance {
    /// Out of 100.
    width: String,
    label: String,
    tip: String,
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

fn metric_label(metric: &str) -> String {
    METRICS
        .into_iter()
        .find(|(each, _)| *each == metric)
        .map_or_else(|| metric.to_string(), |(_, label)| text(label))
}

fn results_of(here: &str, id: &str) -> String {
    format!("{here}?results={id}")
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

/// `12,5 %`, of a share of 1.
fn share(value: Option<f64>, digits: usize) -> String {
    value.map_or_else(
        || NONE.to_string(),
        |value| format!("{} %", decimal(value * 100.0, digits)),
    )
}

/// `+3,2 %`.
fn signed_share(value: f64) -> String {
    let sign = if value > 0.0 { "+" } else { "" };
    format!("{sign}{} %", decimal(value * 100.0, 1))
}

fn ship(experiment: &Experiment, key: &str, name: &str) -> Ship {
    Ship {
        test: experiment.id.clone(),
        version: key.to_string(),
        question: [
            text_with("wx_ship_title", &[("name", name)]),
            text("wx_ship_desc"),
        ]
        .join("\n\n"),
    }
}

fn table(experiment: &Experiment, results: &Results, can_edit: bool) -> Table {
    let primary = results.primary_metric.as_str();
    Table {
        advice: advice(experiment, results, can_edit),
        heads: METRICS
            .into_iter()
            .map(|(metric, label)| Head {
                label: text(label),
                is_primary: metric == primary,
            })
            .collect(),
        rows: results
            .variants
            .iter()
            .enumerate()
            .map(|(at, variant)| {
                let is_applied = experiment.winner_key.as_ref() == Some(&variant.key);
                Row {
                    name: format!("{} · {}", variant.key, variant.name),
                    is_control: at == 0,
                    assigned: variant.assigned,
                    cells: METRICS
                        .into_iter()
                        .filter_map(|(metric, _)| {
                            let result = variant.metrics.get(metric)?;
                            Some(cell(result, metric == primary))
                        })
                        .collect(),
                    messages: variant
                        .messages_first_week
                        .map_or_else(|| NONE.to_string(), |sent| decimal(sent, 1)),
                    ship: (can_edit && !is_applied)
                        .then(|| ship(experiment, &variant.key, &variant.name)),
                    is_applied,
                }
            })
            .collect(),
    }
}

fn cell(result: &MetricResult, is_primary: bool) -> Cell {
    let against = result.vs_control.as_ref();
    Cell {
        is_primary,
        rate: share(result.rate, 1),
        measured: text_with("wx_measured", &[("count", &result.eligible.to_string())]),
        uplift: against.and_then(|against| against.uplift).map(|uplift| {
            let way = if uplift > 0.0 {
                "up"
            } else if uplift < 0.0 {
                "down"
            } else {
                "even"
            };
            Uplift {
                text: signed_share(uplift),
                way,
            }
        }),
        chance: against.and_then(|against| {
            let chance = against.chance_to_beat?;
            let p = against
                .p_value
                .map_or_else(|| NONE.to_string(), |p| format!("{p:.3}"));
            Some(Chance {
                width: format!("{:.1}", (chance * 100.0).clamp(0.0, 100.0)),
                label: text_with("wx_chance", &[("value", &share(Some(chance), 0))]),
                tip: text_with("wx_chance_tip", &[("p", &p)]),
            })
        }),
    }
}

fn advice(experiment: &Experiment, results: &Results, can_edit: bool) -> Advice {
    let advised = &results.recommendation;
    let primary = results.primary_metric.as_str();
    let metric = metric_label(primary);
    let winner = results
        .variants
        .iter()
        .find(|variant| Some(&variant.key) == advised.winner_key.as_ref());
    let plain = |title: &str, body: String| Advice {
        level: "info",
        title: text(title),
        body,
        ship: None,
    };
    match (advised.status.as_str(), winner) {
        ("winner", Some(winner)) => {
            let against = winner
                .metrics
                .get(primary)
                .and_then(|result| result.vs_control.as_ref());
            let uplift = against
                .and_then(|against| against.uplift)
                .map(signed_share)
                .unwrap_or_default();
            let chance = share(against.and_then(|against| against.chance_to_beat), 0);
            Advice {
                level: "success",
                title: text_with("wx_rec_winner_title", &[("name", &winner.name)]),
                body: text_with(
                    "wx_rec_winner_body",
                    &[
                        ("uplift", &uplift),
                        ("metric", &metric),
                        ("chance", &chance),
                    ],
                ),
                ship: can_edit.then(|| ship(experiment, &winner.key, &winner.name)),
            }
        }
        ("control_wins", _) => plain(
            "wx_rec_control_title",
            text_with("wx_rec_control_body", &[("metric", &metric)]),
        ),
        ("no_difference", _) => plain("wx_rec_none_title", text("wx_rec_none_body")),
        _ => {
            let measured = results
                .variants
                .iter()
                .filter_map(|variant| variant.metrics.get(primary))
                .map(|result| result.eligible)
                .min()
                .unwrap_or(0);
            let body = match advised.needed_per_variant.filter(|needed| *needed > 0.0) {
                Some(needed) => text_with(
                    "wx_rec_collecting_body",
                    &[
                        ("current", &measured.to_string()),
                        ("needed", &decimal(needed, 0)),
                        ("metric", &metric),
                    ],
                ),
                None => text_with("wx_rec_collecting_early", &[("metric", &metric)]),
            };
            plain("wx_rec_collecting_title", body)
        }
    }
}
