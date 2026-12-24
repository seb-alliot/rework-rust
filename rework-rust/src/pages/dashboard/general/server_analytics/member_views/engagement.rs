//! Engagement: the members active each day (DAU), over 7 sliding days (WAU)
//! and over 30 sliding days (MAU), and the stickiness DAU/MAU: the share of the
//! month's active members who come back on a given day. The same curve card as
//! Messages.
use runique::prelude::*;

use crate::{
    answers::Anomaly,
    drawing::{
        chart_card::{Card, ChartCard, Metric, SERIES, relative_delta, written_number},
        time_series::Aggregate,
    },
    overview::{Ask, read_annotations},
};
use guild_analytics as analytics;
use pages_core::dashboard::shared::{
    answers::route_answers::{query_in, read_answer},
    writing::translated_texts::{percent, text, text_with},
};

/// What the bot answers to `/analytics/audience/engagement`.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Answer {
    /// Days between two points: 7 when they are weekly.
    step: u32,
    channel_ignored: bool,
    points: Vec<Point>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Point {
    date_key: String,
    dau: f64,
    wau: f64,
    mau: f64,
    prev_dau: f64,
    prev_wau: f64,
    prev_mau: f64,
}

/// What `components/analytics/engagement.html` shows.
#[derive(Serialize)]
pub struct Engagement {
    channel_ignored: bool,
    card: Option<ChartCard>,
    reading: String,
    verdict: String,
    /// The points are weekly.
    is_weekly: bool,
}

/// `None` when the bot didn't answer.
pub async fn load(ask: &Ask<'_>) -> Option<Engagement> {
    let settings = ask.settings;
    let path = format!("/analytics/audience/engagement?{}", settings.query());
    let (answer, annotations) = tokio::join!(
        read_answer::<Answer>(async {
            analytics::activity::engagement::read(
                ask.visit.engine(),
                ask.visit.member.clone(),
                query_in(&path)?,
                ask.visit.request_to(&path),
            )
            .await
        }),
        read_annotations(ask)
    );
    let answer = answer?;
    let points = &answer.points;
    let pick = |read: fn(&Point) -> f64| points.iter().map(read).collect::<Vec<f64>>();
    let tile = |id, label: &str, hint: &str, now: Vec<f64>, before: Vec<f64>, color| Metric {
        id,
        label: text(label),
        short: None,
        hint: Some(text(hint)),
        color,
        format: written_average,
        value: written_average(average(&now)),
        delta: relative_delta(average(&now), average(&before)),
        previous: None,
        invert: false,
        aggregate: Aggregate::Average,
        daily: now,
        prev_daily: before,
        hourly: None,
        breakdown: None,
        anomaly_key: None,
        forecast: false,
        tag: None,
    };
    let stickiness_now = pick(|point| stickiness(point.dau, point.mau));
    let stickiness_before = pick(|point| stickiness(point.prev_dau, point.prev_mau));
    let shown = average(&stickiness_now);
    let metrics = vec![
        tile(
            "dau",
            "anx_eng_dau",
            "anx_eng_dau_hint",
            pick(|point| point.dau),
            pick(|point| point.prev_dau),
            SERIES[0],
        ),
        tile(
            "wau",
            "anx_eng_wau",
            "anx_eng_wau_hint",
            pick(|point| point.wau),
            pick(|point| point.prev_wau),
            SERIES[6],
        ),
        tile(
            "mau",
            "anx_eng_mau",
            "anx_eng_mau_hint",
            pick(|point| point.mau),
            pick(|point| point.prev_mau),
            SERIES[2],
        ),
        Metric {
            format: written_stickiness,
            value: written_stickiness(shown),
            ..tile(
                "stickiness",
                "anx_eng_stickiness",
                "anx_eng_stickiness_hint",
                stickiness_now,
                stickiness_before,
                SERIES[4],
            )
        },
    ];
    let no_anomalies: &[Anomaly] = &[];
    let card = Card {
        settings,
        tab: "engagement",
        metrics,
        dates: points.iter().map(|point| point.date_key.clone()).collect(),
        hourly_possible: false,
        anomalies: no_anomalies,
        annotations: &annotations,
        may_annotate: true,
        member_id: &ask.visit.member.session.user_id,
        may_delete_any: ask.may_delete_any,
        forecast_allowed: false,
        here: ask.here.clone(),
    }
    .draw(None, None);
    Some(Engagement {
        channel_ignored: answer.channel_ignored,
        card,
        reading: text_with(
            "anx_eng_reading_title",
            &[("value", &written_stickiness(shown))],
        ),
        verdict: text(if shown >= 25.0 {
            "anx_eng_verdict_high"
        } else if shown >= 12.0 {
            "anx_eng_verdict_mid"
        } else {
            "anx_eng_verdict_low"
        }),
        is_weekly: answer.step > 1,
    })
}

fn average(values: &[f64]) -> f64 {
    if values.is_empty() {
        0.0
    } else {
        values.iter().sum::<f64>() / values.len() as f64
    }
}

/// DAU over MAU in percent, to one decimal.
fn stickiness(dau: f64, mau: f64) -> f64 {
    if mau > 0.0 {
        (dau / mau * 1000.0).round() / 10.0
    } else {
        0.0
    }
}

fn written_average(value: f64) -> String {
    written_number((value * 10.0).round() / 10.0)
}

fn written_stickiness(value: f64) -> String {
    percent(value, 1)
}
