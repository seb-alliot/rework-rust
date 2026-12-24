//! The summary of the invitation: its figures and its curve.
use runique::prelude::*;

use super::{
    Opened,
    comparisons::{RankedCode, RankingView},
};
use crate::{
    list::optional_percent,
    saved::{Details, Join, Ranking},
};
use pages_core::dashboard::shared::{
    figures::{
        charts::{Chart, Kind, Plot, Series},
        measures::{Change, MetricTab},
    },
    people::shown_members::ShownMember,
    writing::translated_texts::{decimal, number, short_day, text, text_with},
};

/// `(id, label, color, better lower)`.
type Metric = (&'static str, &'static str, &'static str, bool);

const METRICS: [Metric; 3] = [
    ("arrivals", "d7_inv_joins", "var(--series-1)", false),
    ("departures", "d7_inv_departures", "var(--series-4)", true),
    ("net", "d7_inv_remaining", "var(--series-3)", false),
];

#[derive(Serialize)]
pub(super) struct Resume {
    pub(super) latest: Vec<ShownMember>,
    pub(super) latest_names: String,
    pub(super) metrics: Vec<MetricTab>,
    pub(super) chart: Option<Chart>,
    pub(super) ranking: Option<RankingView>,
}

#[derive(Serialize)]
pub(super) struct Kpi {
    pub(super) icon: &'static str,
    pub(super) label: String,
    pub(super) value: String,
    pub(super) hint: String,
    /// `success`, `danger` or empty.
    pub(super) tone: &'static str,
    pub(super) hint_tone: &'static str,
}

/// The values of `metric` over the period, then over the one before.
pub(super) fn series(details: &Details, metric: &str) -> (Vec<f64>, Vec<f64>) {
    let trend = &details.trend;
    let net = |arrivals: &[f64], departures: &[f64]| -> Vec<f64> {
        arrivals
            .iter()
            .enumerate()
            .map(|(at, arrived)| arrived - departures.get(at).copied().unwrap_or_default())
            .collect()
    };
    match metric {
        "departures" => (trend.departures.clone(), trend.previous_departures.clone()),
        "net" => (
            net(&trend.counts, &trend.departures),
            net(&trend.previous_arrivals, &trend.previous_departures),
        ),
        _ => (trend.counts.clone(), trend.previous_arrivals.clone()),
    }
}

pub(super) fn days_value(value: Option<f64>) -> String {
    value.map_or_else(
        || "–".to_string(),
        |value| text_with("d7_inv_days_value", &[("value", &decimal(value, 1))]),
    )
}

pub(super) fn key_figure(icon: &'static str, label: &str, value: String, hint: String) -> Kpi {
    Kpi {
        icon,
        label: text(label),
        value,
        hint,
        tone: "",
        hint_tone: "",
    }
}

/// The summary, on the metric asked.
pub(super) fn resume_of(details: &Details, latest: &[&Join], at: &Opened) -> Resume {
    let members = at.members;
    let metric = at
        .asked
        .one("metric")
        .and_then(|wanted| METRICS.iter().find(|(id, ..)| *id == wanted))
        .unwrap_or(&METRICS[0]);
    Resume {
        latest_names: text_with(
            "fiche_latest_joins",
            &[(
                "names",
                &latest
                    .iter()
                    .map(|join| join.user_tag.as_str())
                    .collect::<Vec<_>>()
                    .join(", "),
            )],
        ),
        latest: latest
            .iter()
            .map(|join| {
                members.show(
                    &join.user_id,
                    Some(&join.user_tag),
                    join.avatar_url.as_deref(),
                )
            })
            .collect(),
        metrics: metrics(details, metric.0, at),
        chart: (!details.trend.labels.is_empty()).then(|| curve(details, metric)),
        ranking: details
            .ranking
            .as_ref()
            .map(|ranking| ranking_of(ranking, at)),
    }
}

fn metrics(details: &Details, opened: &str, at: &Opened) -> Vec<MetricTab> {
    METRICS
        .iter()
        .map(|shown| {
            let (now, before) = series(details, shown.0);
            let total: f64 = now.iter().sum();
            let previous: f64 = before.iter().sum();
            let change = (!before.is_empty()).then(|| Change::since(total, previous));
            MetricTab {
                change: change.map(|change| if shown.3 { change.inverted() } else { change }),
                href: at.asked.with(at.here, &[("metric", Some(shown.0))]),
                active: shown.0 == opened,
                ..MetricTab::new(text(shown.1), number(total as i64), &now, shown.2)
            }
        })
        .collect()
}

fn curve(details: &Details, metric: &Metric) -> Chart {
    let (now, before) = series(details, metric.0);
    let mut series = vec![Series {
        label: text(metric.1),
        kind: Kind::Main,
        values: now.into_iter().map(Some).collect(),
    }];
    if !before.is_empty() {
        series.push(Series {
            label: text("th_previous_period"),
            kind: Kind::Previous,
            values: before.into_iter().map(Some).collect(),
        });
    }
    Plot {
        color: metric.2,
        names: details
            .trend
            .labels
            .iter()
            .map(|key| short_day(key))
            .collect(),
        series,
        range: None,
        has_bars: false,
        written: &|value| number(value as i64),
    }
    .draw()
}

fn ranking_of(ranking: &Ranking, at: &Opened) -> RankingView {
    RankingView {
        rank: ranking
            .rank
            .map_or_else(|| "–".to_string(), |rank| format!("#{rank}")),
        total: format!("/ {}", ranking.total_codes),
        share: text_with(
            "d7_inv_ranking_share",
            &[("pct", &optional_percent(ranking.share_pct))],
        ),
        codes: ranking
            .top_codes
            .iter()
            .enumerate()
            .map(|(rank, top)| RankedCode {
                rank: rank + 1,
                is_this: top.code == at.code,
                code: top.code.clone(),
                joins: text_with("d7_inv_joins_count", &[("count", &top.joins.to_string())]),
                href: at.asked.with(
                    at.here,
                    &[
                        ("invite", Some(top.code.as_str())),
                        ("view", None),
                        ("metric", None),
                    ],
                ),
            })
            .collect(),
    }
}
