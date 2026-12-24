//! Segments side by side: two or three roles, channels (or categories), or two
//! periods. A line a segment on the same chart, and a table of the key figures
//! with how far B is from A. The periods are laid day by day (D1, D2…), not on
//! the calendar. The segments come from the address, picked by a form.
mod form;
mod results;
mod segments;

use runique::prelude::*;

use crate::{
    answers::Activity,
    drawing::chart_card::SERIES,
    overview::Ask,
    tools::filters::{Options, Settings},
};
use form::Form;
use pages_core::dashboard::shared::{
    figures::{charts::Chart, measures::PageTab},
    writing::translated_texts::text,
};
use results::{chart, rows};
use segments::{Kind, read_segments};

pub use segments::Asked;

const TAB: &str = "compare";

/// The measures of the chart, as the bot names them, and their names.
const METRICS: [(&str, &str); 3] = [
    ("messages", "anx_metric_messages"),
    ("activeMembers", "anx_alert_m_active"),
    ("voiceMinutes", "anx_metric_voice"),
];

/// What `components/analytics/compare.html` shows.
#[derive(Serialize)]
pub struct Compare {
    kinds: Vec<PageTab>,
    metrics: Vec<PageTab>,
    form: Form,
    /// What is missing to compare.
    missing: Option<String>,
    voice_unavailable: bool,
    chart: Option<Chart>,
    heads: Vec<Head>,
    rows: Vec<Row>,
}

#[derive(Serialize)]
struct Head {
    label: String,
    color: &'static str,
}

#[derive(Serialize)]
struct Row {
    label: String,
    values: Vec<String>,
    change: String,
}

/// A figure of the table: its label, how it is read in an answer, how it is written.
type Figure = (&'static str, fn(&Activity) -> f64, fn(f64) -> String);

pub async fn load(ask: &Ask<'_>, asked: &Asked, options: &Options) -> Compare {
    let settings = ask.settings;
    let kind = Kind::of(asked.segment.as_deref());
    let metric = METRICS
        .iter()
        .find(|(id, _)| settings.metric.as_deref() == Some(id))
        .unwrap_or(&METRICS[0])
        .0;
    let picked = [&asked.a, &asked.b, &asked.c].map(|pick| {
        pick.as_ref()
            .filter(|pick| !pick.trim().is_empty())
            .cloned()
    });
    let since = asked.since.clone().unwrap_or_default();
    let until = asked.until.clone().unwrap_or_default();
    let choices = match kind {
        Kind::Role => options.compare_roles(),
        _ => options.compare_places(),
    };
    let name_of = |id: &str| {
        choices
            .iter()
            .find(|choice| choice.id == id)
            .map_or_else(String::new, |choice| choice.name.clone())
    };
    // The address of this view with the segments kept, `changes` made to it.
    let kept = |changes: &[(&'static str, Option<String>)]| {
        let mut all: Vec<(&'static str, Option<String>)> = vec![
            (
                "segment",
                (kind != Kind::Role).then(|| kind.id().to_string()),
            ),
            ("a", picked[0].clone()),
            ("b", picked[1].clone()),
            ("c", picked[2].clone()),
            ("since", Some(since.clone()).filter(|day| !day.is_empty())),
            ("until", Some(until.clone()).filter(|day| !day.is_empty())),
        ];
        all.extend_from_slice(changes);
        settings.href(TAB, &all)
    };
    let kinds = kind_tabs(kind, settings);
    let metrics = METRICS
        .iter()
        .map(|(id, label)| PageTab {
            label: text(label),
            icon: "",
            href: kept(&[("metric", Some((*id).to_string()))]),
            active: *id == metric,
        })
        .collect();
    let form = Form::of(kind, &picked, [&since, &until], choices.clone(), settings);
    let segments = read_segments(ask, settings, kind, &picked, &since, &until, &name_of).await;
    let Some(segments) = segments else {
        return Compare {
            kinds,
            metrics,
            form,
            missing: Some(text(if kind == Kind::Period {
                "anx_cmp_need_period"
            } else {
                "anx_cmp_need_two"
            })),
            voice_unavailable: false,
            chart: None,
            heads: Vec::new(),
            rows: Vec::new(),
        };
    };
    Compare {
        kinds,
        metrics,
        form,
        missing: None,
        voice_unavailable: metric == "voiceMinutes"
            && segments.iter().any(|segment| {
                segment
                    .activity
                    .as_ref()
                    .is_some_and(|activity| !activity.voice_available)
            }),
        chart: Some(chart(&segments, kind, metric)),
        heads: segments
            .iter()
            .enumerate()
            .map(|(at, segment)| Head {
                label: segment.label.clone(),
                color: SERIES[at],
            })
            .collect(),
        rows: rows(&segments),
    }
}

fn kind_tabs(kind: Kind, settings: &Settings) -> Vec<PageTab> {
    [
        (Kind::Role, "anx_cmp_roles"),
        (Kind::Channel, "anx_cmp_channels"),
        (Kind::Period, "anx_cmp_periods"),
    ]
    .into_iter()
    .map(|(each, label)| PageTab {
        label: text(label),
        icon: "",
        // Another kind of segment empties the picks.
        href: settings.href(
            TAB,
            &[(
                "segment",
                (each != Kind::Role).then(|| each.id().to_string()),
            )],
        ),
        active: each == kind,
    })
    .collect()
}
