//! Temps de réponse: how long a turn of speech waits before another member
//! writes in the channel, and how many stay without an answer (over six
//! hours). The chart follows the median delay or the share left unanswered
//! day by day; under it, how the delays fall and each channel. It follows
//! every filter.
use runique::prelude::*;

use crate::{
    answers::Anomaly,
    drawing::{
        chart_card::{Card, ChartCard, Metric, SERIES, relative_delta, written_number},
        time_series::Aggregate,
    },
    overview::{Ask, read_annotations},
};
use guild_analytics::conversation::response_times;
use pages_core::dashboard::shared::{
    answers::route_answers::{query_in, read_answer},
    page::page_links::channel_sheet,
    writing::translated_texts::{duration, percent, text},
};

/// What the bot answers to `/analytics/conversation/responses`.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Answer {
    user_ignored: bool,
    total: Summary,
    previous: Summary,
    daily: Vec<Daily>,
    channels: Vec<ChannelSummary>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Summary {
    turns: f64,
    unanswered: f64,
    unanswered_rate: Option<f64>,
    median_sec: Option<f64>,
    buckets: Vec<Bucket>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Bucket {
    key: String,
    count: f64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Daily {
    date_key: String,
    median_sec: Option<f64>,
    unanswered_rate: Option<f64>,
    turns: f64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct ChannelSummary {
    channel_id: String,
    name: Option<String>,
    turns: f64,
    unanswered_rate: Option<f64>,
    median_sec: Option<f64>,
}

/// What `components/analytics/responses.html` shows.
#[derive(Serialize)]
pub struct Responses {
    user_ignored: bool,
    is_empty: bool,
    card: Option<ChartCard>,
    delays: Vec<Delay>,
    channels: Vec<Row>,
}

#[derive(Serialize)]
struct Delay {
    label: String,
    percent: f64,
    share: String,
    /// Without an answer: drawn in grey.
    is_none: bool,
}

#[derive(Serialize)]
struct Row {
    name: String,
    sheet: Option<String>,
    turns: String,
    median: String,
    unanswered: String,
    /// What the columns are sorted by, `-1` without a value.
    sort_turns: f64,
    sort_median: f64,
    sort_unanswered: f64,
}

/// `None` when the bot didn't answer.
pub async fn load(ask: &Ask<'_>) -> Option<Responses> {
    let path = format!("/analytics/conversation/responses?{}", ask.settings.query());
    let (answer, annotations) = tokio::join!(
        read_answer::<Answer>(async {
            response_times::read(
                ask.visit.engine(),
                ask.visit.member.clone(),
                query_in(&path)?,
            )
            .await
        }),
        read_annotations(ask),
    );
    let answer = answer?;
    let total = &answer.total;
    let previous = &answer.previous;
    if total.turns == 0.0 {
        return Some(Responses {
            user_ignored: answer.user_ignored,
            is_empty: true,
            card: None,
            delays: Vec::new(),
            channels: Vec::new(),
        });
    }
    // A day without a turn has no median: it keeps the last one known, not to
    // draw a fall to zero that would say « answered at once ».
    let mut last = 0.0;
    let medians: Vec<f64> = answer
        .daily
        .iter()
        .map(|day| {
            if let Some(median) = day.median_sec {
                last = median;
            }
            last
        })
        .collect();
    let metric = |id, label: &str, hint: &str, color, format: fn(f64) -> String| Metric {
        id,
        label: text(label),
        short: None,
        hint: Some(text(hint)),
        color,
        format,
        value: String::new(),
        delta: None,
        previous: None,
        invert: true,
        aggregate: Aggregate::Average,
        daily: Vec::new(),
        prev_daily: Vec::new(),
        hourly: None,
        breakdown: None,
        anomaly_key: None,
        forecast: false,
        tag: None,
    };
    let metrics = vec![
        Metric {
            value: total.median_sec.map_or_else(|| "–".to_string(), duration),
            delta: total
                .median_sec
                .zip(previous.median_sec.filter(|median| *median != 0.0))
                .and_then(|(now, before)| relative_delta(now, before)),
            daily: medians,
            ..metric(
                "median",
                "anx_resp_median",
                "anx_resp_median_hint",
                SERIES[0],
                duration,
            )
        },
        Metric {
            value: total
                .unanswered_rate
                .map_or_else(|| "–".to_string(), |rate| percent(rate, 1)),
            delta: total
                .unanswered_rate
                .zip(previous.unanswered_rate.filter(|rate| *rate != 0.0))
                .and_then(|(now, before)| relative_delta(now, before)),
            daily: answer
                .daily
                .iter()
                .map(|day| day.unanswered_rate.unwrap_or_default())
                .collect(),
            ..metric(
                "unanswered",
                "anx_resp_unanswered",
                "anx_resp_unanswered_hint",
                SERIES[1],
                |rate| percent(rate, 1),
            )
        },
        Metric {
            value: written_number(total.turns),
            delta: relative_delta(total.turns, previous.turns),
            invert: false,
            aggregate: Aggregate::Sum,
            daily: answer.daily.iter().map(|day| day.turns).collect(),
            ..metric(
                "turns",
                "anx_resp_turns",
                "anx_resp_turns_hint",
                SERIES[2],
                written_number,
            )
        },
    ];
    // There is no curve of the period before: the card doesn't compare.
    let mut settings = ask.settings.clone();
    settings.compare = false;
    let no_anomalies: &[Anomaly] = &[];
    let card = Card {
        settings: &settings,
        tab: "responses",
        metrics,
        dates: answer
            .daily
            .iter()
            .map(|day| day.date_key.clone())
            .collect(),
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

    let mut delays: Vec<(String, f64, bool)> = total
        .buckets
        .iter()
        .map(|bucket| (bucket_label(&bucket.key), bucket.count, false))
        .collect();
    delays.push((text("anx_resp_none"), total.unanswered, true));
    let all: f64 = delays.iter().map(|(_, count, _)| count).sum();
    let mut channels: Vec<&ChannelSummary> = answer.channels.iter().collect();
    channels.sort_by(|a, b| b.turns.total_cmp(&a.turns));
    Some(Responses {
        user_ignored: answer.user_ignored,
        is_empty: false,
        card,
        delays: delays
            .into_iter()
            .map(|(label, count, is_none)| {
                let share = if all > 0.0 { count / all * 100.0 } else { 0.0 };
                Delay {
                    label,
                    percent: share.max(1.0),
                    share: percent(share, 0),
                    is_none,
                }
            })
            .collect(),
        channels: channels
            .into_iter()
            .map(|channel| Row {
                sheet: channel_sheet(ask.visit.guild_id(), &channel.channel_id),
                name: channel
                    .name
                    .as_ref()
                    .map_or_else(|| text("anx_channel_deleted"), |name| format!("#{name}")),
                turns: written_number(channel.turns),
                median: channel.median_sec.map_or_else(|| "–".to_string(), duration),
                unanswered: channel
                    .unanswered_rate
                    .map_or_else(|| "–".to_string(), |rate| percent(rate, 1)),
                sort_turns: channel.turns,
                sort_median: channel.median_sec.unwrap_or(-1.0),
                sort_unanswered: channel.unanswered_rate.unwrap_or(-1.0),
            })
            .collect(),
    })
}

fn bucket_label(key: &str) -> String {
    match key {
        "under1m" => text("anx_resp_b1"),
        "under5m" => text("anx_resp_b5"),
        "under15m" => text("anx_resp_b15"),
        "under1h" => text("anx_resp_b60"),
        "under6h" => text("anx_resp_b360"),
        _ => key.to_string(),
    }
}
