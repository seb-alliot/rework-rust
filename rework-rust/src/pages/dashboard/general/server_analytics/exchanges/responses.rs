//! Temps de réponse: how long a turn of speech waits before another member
//! writes in the channel, and how many stay without an answer (over six
//! hours). The chart follows the median delay or the share left unanswered
//! day by day; under it, how the delays fall and each channel. It follows
//! every filter.
use runique::prelude::*;

use guild_analytics::conversation::response_times;
use server_analytics_frame::{
    drawing::{
        chart_card::{ChartCard, Metric, SERIES, relative_delta, written_number},
        time_series::Aggregate,
    },
    overview::{Ask, read_annotations},
};
use tools::{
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
    if total.turns == 0.0 {
        return Some(Responses {
            user_ignored: answer.user_ignored,
            is_empty: true,
            card: None,
            delays: Vec::new(),
            channels: Vec::new(),
        });
    }
    // There is no curve of the period before: the card doesn't compare.
    let mut settings = ask.settings.clone();
    settings.compare = false;
    let dates = answer
        .daily
        .iter()
        .map(|day| day.date_key.clone())
        .collect();
    let metrics = metrics(&answer);
    let card = ask.daily_card(&settings, "responses", metrics, dates, &annotations, false);
    let mut channels: Vec<&ChannelSummary> = answer.channels.iter().collect();
    channels.sort_by(|a, b| b.turns.total_cmp(&a.turns));
    Some(Responses {
        user_ignored: answer.user_ignored,
        is_empty: false,
        card,
        delays: delays(total),
        channels: channels
            .into_iter()
            .map(|channel| Row::of(channel, ask.visit.guild_id()))
            .collect(),
    })
}

fn metrics(answer: &Answer) -> Vec<Metric> {
    let (total, previous) = (&answer.total, &answer.previous);
    // A day without a turn has no median: it keeps the last one known, not to
    // draw a fall to zero that would say « answered at once ».
    let mut last = 0.0;
    let medians = answer.daily.iter().map(|day| {
        last = day.median_sec.unwrap_or(last);
        last
    });
    let medians = medians.collect();
    let since = |now: Option<f64>, before: Option<f64>| {
        let (now, before) = now.zip(before.filter(|before| *before != 0.0))?;
        relative_delta(now, before)
    };
    let written_rate = |rate| percent(rate, 1);
    vec![
        Metric {
            hint: Some(text("anx_resp_median_hint")),
            value: total.median_sec.map_or_else(|| "–".to_string(), duration),
            delta: since(total.median_sec, previous.median_sec),
            invert: true,
            aggregate: Aggregate::Average,
            daily: medians,
            ..Metric::plain("median", "anx_resp_median", SERIES[0], duration)
        },
        Metric {
            hint: Some(text("anx_resp_unanswered_hint")),
            value: written_or_dash(total.unanswered_rate),
            delta: since(total.unanswered_rate, previous.unanswered_rate),
            invert: true,
            aggregate: Aggregate::Average,
            daily: answer
                .daily
                .iter()
                .map(|day| day.unanswered_rate.unwrap_or_default())
                .collect(),
            ..Metric::plain("unanswered", "anx_resp_unanswered", SERIES[1], written_rate)
        },
        Metric {
            hint: Some(text("anx_resp_turns_hint")),
            value: written_number(total.turns),
            delta: relative_delta(total.turns, previous.turns),
            daily: answer.daily.iter().map(|day| day.turns).collect(),
            ..Metric::plain("turns", "anx_resp_turns", SERIES[2], written_number)
        },
    ]
}

fn written_or_dash(rate: Option<f64>) -> String {
    rate.map_or_else(|| "–".to_string(), |rate| percent(rate, 1))
}

/// How the delays fall, then the turns without an answer.
fn delays(total: &Summary) -> Vec<Delay> {
    let answered: f64 = total.buckets.iter().map(|bucket| bucket.count).sum();
    let all = answered + total.unanswered;
    let delay = |label, count: f64, is_none| {
        let share = if all > 0.0 { count / all * 100.0 } else { 0.0 };
        Delay {
            label,
            percent: share.max(1.0),
            share: percent(share, 0),
            is_none,
        }
    };
    let buckets = total.buckets.iter();
    buckets
        .map(|bucket| delay(bucket_label(&bucket.key), bucket.count, false))
        .chain([delay(text("anx_resp_none"), total.unanswered, true)])
        .collect()
}

impl Row {
    fn of(channel: &ChannelSummary, guild_id: &str) -> Self {
        Self {
            sheet: channel_sheet(guild_id, &channel.channel_id),
            name: channel
                .name
                .as_ref()
                .map_or_else(|| text("anx_channel_deleted"), |name| format!("#{name}")),
            turns: written_number(channel.turns),
            median: channel.median_sec.map_or_else(|| "–".to_string(), duration),
            unanswered: written_or_dash(channel.unanswered_rate),
            sort_turns: channel.turns,
            sort_median: channel.median_sec.unwrap_or(-1.0),
            sort_unanswered: channel.unanswered_rate.unwrap_or(-1.0),
        }
    }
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
