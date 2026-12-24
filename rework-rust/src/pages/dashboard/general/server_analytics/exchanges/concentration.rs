//! Concentration de l'activité: does the server stand on a handful of
//! members? The share of the 1 % and 10 % most active, how many members make
//! half of the activity, the Gini index, and the Lorenz curve (the further it
//! goes from the diagonal, the more the activity is held by few). It follows
//! every filter.
use runique::prelude::*;

use crate::{
    drawing::chart_card::{SERIES, written_number},
    overview::Ask,
};
use guild_analytics::conversation::concentration;
use pages_core::dashboard::shared::{
    answers::route_answers::{query_in, read_answer},
    figures::{
        charts::{Chart, Kind, Plot, Series},
        measures::{Change, Figure, PageTab},
    },
    writing::translated_texts::{decimal, percent, text, text_with},
};

/// What the bot answers to `/analytics/conversation/concentration`.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Answer {
    available: bool,
    current: Option<Stats>,
    previous: Option<Stats>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Stats {
    members: f64,
    top1_share: f64,
    top10_share: f64,
    members_for_half: f64,
    gini: f64,
    lorenz: Vec<Point>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Point {
    members: f64,
    activity: f64,
}

/// What `components/analytics/concentration.html` shows.
#[derive(Serialize)]
pub struct Concentration {
    metrics: Vec<PageTab>,
    /// The bot can't say for these filters.
    is_unavailable: bool,
    figures: Vec<Figure>,
    lorenz_description: String,
    chart: Option<Chart>,
    verdict: String,
}

/// `None` when the bot didn't answer.
pub async fn load(ask: &Ask<'_>) -> Option<Concentration> {
    let settings = ask.settings;
    let metric = if settings.metric.as_deref() == Some("voice") {
        "voice"
    } else {
        "messages"
    };
    let answer = read_answer::<Answer>(async {
        let path = format!(
            "/analytics/conversation/concentration?{}&metric={metric}",
            settings.query()
        );
        concentration::read(
            ask.visit.engine(),
            ask.visit.member.clone(),
            query_in(&path)?,
            ask.visit.request_to(&path),
        )
        .await
    })
    .await?;
    let metrics = [
        ("messages", "anx_metric_messages"),
        ("voice", "anx_metric_voice"),
    ]
    .into_iter()
    .map(|(id, label)| PageTab {
        label: text(label),
        icon: "",
        href: settings.href("concentration", &[("metric", Some(id.to_string()))]),
        active: id == metric,
    })
    .collect();
    let mut view = Concentration {
        metrics,
        is_unavailable: !answer.available,
        figures: Vec::new(),
        lorenz_description: String::new(),
        chart: None,
        verdict: String::new(),
    };
    let (Some(now), Some(before)) = (answer.current.as_ref(), answer.previous.as_ref()) else {
        return Some(view);
    };
    if !answer.available {
        return Some(view);
    }
    let compare = settings.compare;
    let change = |now: f64, before: f64, inverted: bool| {
        compare.then(|| {
            let change = Change::since(now, before);
            if inverted { change.inverted() } else { change }
        })
    };
    view.figures = vec![
        Figure::new("anx_conc_top1", percent(now.top1_share, 1))
            .hint(text("anx_conc_top1_hint"))
            .changed(change(now.top1_share, before.top1_share, true)),
        Figure::new("anx_conc_top10", percent(now.top10_share, 1)).changed(change(
            now.top10_share,
            before.top10_share,
            true,
        )),
        Figure::new("anx_conc_half", written_number(now.members_for_half))
            .hint(text("anx_conc_half_hint"))
            .changed(change(now.members_for_half, before.members_for_half, false)),
        Figure::new("anx_conc_gini", decimal(now.gini, 2))
            .hint(text("anx_conc_gini_hint"))
            .changed(change(now.gini, before.gini, true)),
    ];
    view.lorenz_description = text_with(
        "anx_conc_lorenz_desc",
        &[("members", &written_number(now.members))],
    );
    let written = |value: f64| percent(value, 0);
    view.chart = Some(
        Plot {
            color: SERIES[0],
            names: now
                .lorenz
                .iter()
                .map(|point| format!("{} %", decimal(point.members, 1)))
                .collect(),
            series: vec![
                Series {
                    label: text("anx_conc_curve"),
                    kind: Kind::Main,
                    values: now
                        .lorenz
                        .iter()
                        .map(|point| Some(point.activity))
                        .collect(),
                },
                Series {
                    label: text("anx_conc_equality"),
                    kind: Kind::Previous,
                    values: now.lorenz.iter().map(|point| Some(point.members)).collect(),
                },
            ],
            range: None,
            has_bars: false,
            written: &written,
        }
        .draw(),
    );
    view.verdict = text(if now.gini >= 0.8 {
        "anx_conc_verdict_high"
    } else if now.gini >= 0.6 {
        "anx_conc_verdict_mid"
    } else {
        "anx_conc_verdict_low"
    });
    Some(view)
}
