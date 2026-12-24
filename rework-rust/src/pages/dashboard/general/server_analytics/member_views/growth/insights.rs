//! How long the members stay, and where they come from.
use runique::prelude::*;

use super::bot_answers::InsightsAnswer;
use crate::drawing::chart_card::{
    SERIES, SERIES_NEUTRAL, day_and_month, relative_delta, written_number,
};
use pages_core::dashboard::shared::{
    figures::{
        charts::{Chart, Layer, stacked},
        measures::{Change, Figure},
    },
    writing::translated_texts::{percent, text, text_with},
};

#[derive(Serialize)]
pub(super) struct Insights {
    figures: Vec<Figure>,
    /// The arrivals of each day, piled up by source.
    sources: Option<Chart>,
    tenure: Vec<Tenure>,
    unknown_tenure: Option<String>,
}

#[derive(Serialize)]
struct Tenure {
    label: String,
    percent: f64,
    value: String,
}

/// How an invitation source is named: its label, its custom address, « unknown ».
pub fn source_label(kind: &str, label: Option<&str>, key: &str) -> String {
    match kind {
        "unknown" => text("anx_funnel_source_unknown"),
        "vanity" => text_with(
            "anx_funnel_source_vanity",
            &[("code", label.unwrap_or_default())],
        ),
        _ => label.unwrap_or(key).to_string(),
    }
}

pub(super) fn insights_shown(answer: &InsightsAnswer, compare: bool) -> Insights {
    let quick = &answer.quick_leave;
    let quick_change = match (quick.rate, quick.previous_rate) {
        (Some(rate), Some(previous)) if compare && previous != 0.0 => {
            relative_delta(rate, previous).map(|delta| Change::percent(delta).inverted())
        }
        _ => None,
    };
    let sources = &answer.sources;
    let mut layers: Vec<Layer> = sources
        .groups
        .iter()
        .enumerate()
        .map(|(at, group)| Layer {
            label: source_label(&group.kind, group.label.as_deref(), &group.key),
            color: SERIES[at % SERIES.len()],
            values: group.values.clone(),
        })
        .collect();
    if sources.other.iter().any(|value| *value > 0.0) {
        layers.push(Layer {
            label: text("anx_breakdown_other"),
            color: SERIES_NEUTRAL,
            values: sources.other.clone(),
        });
    }
    let buckets = &answer.departures.by_tenure;
    let most = buckets
        .iter()
        .map(|bucket| bucket.count)
        .fold(1.0, f64::max);
    Insights {
        figures: vec![
            Figure::new("anx_funnel_joined", written_number(quick.joined)),
            Figure::new("anx_growth_left", written_number(answer.departures.total)),
            Figure::new(
                "anx_growth_quick_leave",
                quick
                    .rate
                    .map_or_else(|| "–".to_string(), |rate| percent(rate, 1)),
            )
            .hint(text("anx_growth_quick_leave_hint"))
            .changed(quick_change),
        ],
        sources: (!layers.is_empty()).then(|| {
            stacked(
                sources
                    .dates
                    .iter()
                    .map(|date| day_and_month(date))
                    .collect(),
                layers,
                &written_number,
            )
        }),
        tenure: buckets
            .iter()
            .map(|bucket| Tenure {
                label: match bucket.key.as_str() {
                    "under1d" => text("anx_tenure_1d"),
                    "under7d" => text("anx_tenure_7d"),
                    "under30d" => text("anx_tenure_30d"),
                    "under180d" => text("anx_tenure_180d"),
                    "over180d" => text("anx_tenure_more"),
                    other => other.to_string(),
                },
                percent: (bucket.count / most * 100.0).max(1.0),
                value: written_number(bucket.count),
            })
            .collect(),
        unknown_tenure: (answer.departures.unknown_tenure > 0.0).then(|| {
            text_with(
                "anx_growth_tenure_unknown",
                &[("count", &written_number(answer.departures.unknown_tenure))],
            )
        }),
    }
}
