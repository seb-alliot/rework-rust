//! The versions compared: who stays, who talks, what to do of it.
use runique::prelude::*;

use super::NONE;
use crate::answer::{Experiment, MetricResult, Results};
use pages_core::dashboard::shared::writing::translated_texts::{decimal, text, text_with};

/// What a version is measured on, in the order of the table, with its text.
pub(super) const METRICS: [(&str, &str); 4] = [
    ("retained_d7", "wx_metric_d7"),
    ("activated_d7", "wx_metric_activated"),
    ("retained_d1", "wx_metric_d1"),
    ("retained_d30", "wx_metric_d30"),
];

pub(super) const USUAL_METRIC: &str = "retained_d7";

#[derive(Serialize)]
pub(super) struct ResultsShown {
    pub(super) title: String,
    /// Where they are read again.
    pub(super) address: String,
    /// None when the bot didn't answer.
    pub(super) table: Option<Table>,
}

#[derive(Serialize)]
pub(super) struct Table {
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

pub(super) fn metric_label(metric: &str) -> String {
    METRICS
        .into_iter()
        .find(|(each, _)| *each == metric)
        .map_or_else(|| metric.to_string(), |(_, label)| text(label))
}

pub(super) fn results_of(here: &str, id: &str) -> String {
    format!("{here}?results={id}")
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

pub(super) fn table(experiment: &Experiment, results: &Results, can_edit: bool) -> Table {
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
                            Some(result_cell(result, metric == primary))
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

fn result_cell(result: &MetricResult, is_primary: bool) -> Cell {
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
